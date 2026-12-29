import 'dart:typed_data';

import 'package:image_picker/image_picker.dart';
import 'package:material_ui/material_ui.dart';

import 'package:mobile/api_models.dart' show PalletLabel;

import '../components/scan_field.dart';
import 'package:mobile/api_models.dart' show ScannedPallet, LotDto, LotCountDto, StorageLocation;
import 'package:mobile/api_views.dart';
import '../service.dart';
import 'report_issue_screen.dart' show photoContentType;

/// The counts typed for one incoming lot.
class _CountFields {
  _CountFields(LotDto lot)
      : expected = lot.itemQty,
        received = TextEditingController(text: '${lot.itemQty}'),
        damaged = TextEditingController(text: '0'),
        reason = TextEditingController();
  final int expected;
  final TextEditingController received;
  final TextEditingController damaged;
  final TextEditingController reason;

  void dispose() {
    received.dispose();
    damaged.dispose();
    reason.dispose();
  }
}

/// The counts to send, or what is wrong with them: whole numbers of 0 or more, and a reason for
/// any damage.
(List<LotCountDto>?, String?) readCounts(List<LotDto> lots, Map<int, ({String received, String damaged, String reason})> typed) {
  final counts = <LotCountDto>[];
  for (final lot in lots) {
    final t = typed[lot.id];
    if (t == null) continue;
    final received = int.tryParse(t.received.trim().isEmpty ? '0' : t.received.trim());
    final damaged = int.tryParse(t.damaged.trim().isEmpty ? '0' : t.damaged.trim());
    if (received == null || damaged == null || received < 0 || damaged < 0) return (null, '${lot.sku}: counts are whole numbers, 0 or more');
    if (damaged > 0 && t.reason.trim().isEmpty) return (null, '${lot.sku}: say why $damaged are damaged');
    counts.add(lotCount(lotId: lot.id, received: received, damaged: damaged, damageReason: t.reason));
  }
  return (counts, null);
}

/// Receiving: scan a pallet, receive it (counting what arrived when the quantity differs, with a
/// photo if there is damage; design.md §19.2), see where it goes, then scan the location to store
/// it. Stock that wasn't on the ASN is recorded with "Unexpected item". A pallet without a usable
/// bar code is labelled first ("No label? Label this pallet", §19.4): it gets an LPN and is
/// received in the same pass.
class ReceiveScreen extends StatefulWidget {
  const ReceiveScreen({super.key, required this.service, this.warehouseId = 1});

  final Service service;
  final int warehouseId;

  @override
  State<ReceiveScreen> createState() => _ReceiveScreenState();
}

class _ReceiveScreenState extends State<ReceiveScreen> {
  ScannedPallet? pallet;
  StorageLocation? suggestion;
  String? message;
  String? error;
  bool busy = false;
  // Changes after each finished pallet, so the scan fields start empty again.
  int round = 0;
  // "Quantity differs": the counts per incoming lot
  bool differs = false;
  final Map<int, _CountFields> fields = {};
  Uint8List? photo;
  String photoType = 'image/jpeg';
  // "Unexpected item"
  bool extra = false;
  final extraSku = TextEditingController();
  final extraQty = TextEditingController();
  final extraLot = TextEditingController();
  // The pallet just labelled, and the last unexpected item's pallet (to label it)
  PalletLabel? labelled;
  ({int loadId, int palletId, String code})? lastExtra;

  @override
  void dispose() {
    for (final f in fields.values) {
      f.dispose();
    }
    extraSku.dispose();
    extraQty.dispose();
    extraLot.dispose();
    super.dispose();
  }

  void _resetCounts(ScannedPallet? p) {
    for (final f in fields.values) {
      f.dispose();
    }
    fields.clear();
    for (final lot in p?.lots ?? const <LotDto>[]) {
      if (lot.status == 'INCOMING') fields[lot.id] = _CountFields(lot);
    }
    differs = false;
    photo = null;
  }

  Future<void> _takePhoto() async {
    final picked = await ImagePicker().pickImage(source: ImageSource.camera, maxWidth: 1600, imageQuality: 80);
    if (picked == null) return;
    final bytes = await picked.readAsBytes();
    setState(() {
      photo = bytes;
      photoType = picked.mimeType ?? photoContentType(picked.name);
    });
  }

  Future<void> _run(Future<void> Function() work) async {
    setState(() {
      busy = true;
      error = null;
    });
    try {
      await work();
    } catch (e) {
      setState(() => error = e.toString());
    } finally {
      setState(() => busy = false);
    }
  }

  Future<void> _loadPallet(String code) => _run(() async {
        final scanned = await widget.service.scanPallet(code);
        StorageLocation? suggested;
        String? problem;
        if (scanned.step == PalletStep.putaway) {
          try {
            suggested = await widget.service.getPutaway(scanned.id);
          } on ApiException catch (e) {
            problem = e.message;
          }
        }
        setState(() {
          if (pallet?.id != scanned.id || scanned.step != PalletStep.receive) _resetCounts(scanned);
          pallet = scanned;
          suggestion = suggested;
          message = null;
          error = problem;
        });
      });

  Future<void> _receive() => _run(() async {
        final p = pallet!;
        List<LotCountDto>? counts;
        if (differs) {
          final typed = {for (final e in fields.entries) e.key: (received: e.value.received.text, damaged: e.value.damaged.text, reason: e.value.reason.text)};
          final (read, problem) = readCounts(p.lots, typed);
          if (problem != null) {
            setState(() => error = problem);
            return;
          }
          counts = read;
        }
        final queued = widget.service.queue.length;
        final result = await widget.service.receivePallet(p.loadId!, p.id, counts: counts);
        if (widget.service.queue.length > queued) {
          // Offline: the receipt waits in the queue; move on to the next pallet. A photo needs the network.
          setState(() {
            message = photo == null ? result : '$result. The photo needs the network: add it from the web later.';
            pallet = null;
            suggestion = null;
            _resetCounts(null);
            round++;
          });
          return;
        }
        var done = result;
        if (photo != null) {
          try {
            await widget.service.uploadReceiptPhoto(p.loadId!, p.id, photo!, photoType);
            done = '$result, with a photo';
          } on ApiException catch (e) {
            done = '$result; the photo wasn\'t saved: ${e.message}';
          }
        }
        await _loadPallet(p.scanCode);
        setState(() => message = done);
      });

  Future<void> _receiveExtra() => _run(() async {
        final p = pallet!;
        final qty = int.tryParse(extraQty.text.trim());
        if (extraSku.text.trim().isEmpty || qty == null || qty <= 0) {
          setState(() => error = 'Scan the item and enter how many');
          return;
        }
        final made = await widget.service.receiveExtra(p.loadId!, sku: extraSku.text, qty: qty, lotCode: extraLot.text);
        setState(() {
          lastExtra = made == null ? null : (loadId: p.loadId!, palletId: made.palletId, code: made.palletScanCode);
          message = made == null
              ? 'Unexpected $qty × ${extraSku.text.trim()} saved offline; it will be sent when the network is back.'
              : 'Unexpected $qty × ${extraSku.text.trim()} received onto pallet ${made.palletScanCode}: label it, then scan it to put it away.';
          extra = false;
          extraSku.clear();
          extraQty.clear();
          extraLot.clear();
        });
      });

  /// Gives the pallet its LPN and goes on with it, as if its new label had been scanned.
  Future<void> _label(int loadId, int palletId) => _run(() async {
        final label = await widget.service.labelPallet(loadId, palletId, replace: true);
        setState(() {
          labelled = label;
          lastExtra = null;
        });
        await _loadPallet(label.lpn);
        setState(() => message = label.message);
      });

  /// Chooses the pallet that came without a usable bar code among those still to receive.
  Future<void> _chooseToLabel() async {
    setState(() => error = null);
    List<({int loadId, int palletId, String title, String subtitle})> choices;
    try {
      final loads = await widget.service.openPallets(widget.warehouseId);
      choices = [
        for (final l in loads)
          for (final p in l.pallets)
            (
              loadId: l.loadId,
              palletId: p.palletId,
              title: '${l.referenceNumber ?? 'Load ${l.loadId}'}${l.dockName != null ? ' · dock ${l.dockName}' : ''}',
              subtitle: '${p.contents}${p.scanCode != null ? ' · code ${p.scanCode}' : ' · no code'}',
            ),
      ];
    } catch (e) {
      setState(() => error = e.toString());
      return;
    }
    if (!mounted) return;
    final chosen = await showDialog<({int loadId, int palletId})>(
      context: context,
      builder: (context) => AlertDialog(
        title: const Text('Which pallet?'),
        content: SizedBox(
          width: double.maxFinite,
          child: choices.isEmpty
              ? const Text('No pallets are waiting to be received at the docks.', key: Key('noOpenPallets'))
              : ListView(shrinkWrap: true, children: [
                  for (final c in choices)
                    ListTile(
                      key: Key('label-${c.palletId}'),
                      title: Text(c.title),
                      subtitle: Text(c.subtitle),
                      onTap: () => Navigator.pop(context, (loadId: c.loadId, palletId: c.palletId)),
                    ),
                ]),
        ),
        actions: [TextButton(onPressed: () => Navigator.pop(context), child: const Text('Cancel'))],
      ),
    );
    if (chosen != null) await _label(chosen.loadId, chosen.palletId);
  }

  Future<void> _putAway(String locationCode) => _run(() async {
        final stored = await widget.service.putAway(pallet!.id, locationCode);
        setState(() {
          message = stored == null
              ? 'Pallet ${pallet!.scanCode} saved offline for $locationCode; it will be sent when the network is back.'
              : 'Pallet ${pallet!.scanCode} stored in ${stored.name}. Scan the next pallet.';
          pallet = null;
          suggestion = null;
          round++;
        });
      });

  Future<void> _crossDock(String laneCode) => _run(() async {
        final p = pallet!;
        final moved = await widget.service.crossDock(p.id, laneCode);
        final done = 'Cross-docked to $laneCode (pallet $moved).';
        if (p.crossDockRemainder > 0) {
          await _loadPallet(p.scanCode);
          setState(() => message = '$done Now put the other ${p.crossDockRemainder} away.');
        } else {
          setState(() {
            message = '$done Scan the next pallet.';
            pallet = null;
            suggestion = null;
            round++;
          });
        }
      });

  @override
  Widget build(BuildContext context) {
    final p = pallet;
    return Scaffold(
      appBar: AppBar(title: const Text('Receive')),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          ScanField(key: ValueKey('pallet-$round'), label: 'Pallet', enabled: !busy, onSubmitted: _loadPallet),
          if (p == null)
            Align(
              alignment: Alignment.centerLeft,
              child: TextButton.icon(
                  key: const Key('noLabel'), onPressed: busy ? null : _chooseToLabel, icon: const Icon(Icons.qr_code_2), label: const Text('No label? Label this pallet')),
            ),
          if (labelled != null && p != null && labelled!.palletId == p.id)
            Card(
              child: ListTile(
                leading: const Icon(Icons.qr_code_2, size: 36),
                title: Text(labelled!.lpn, key: const Key('newLpn'), style: Theme.of(context).textTheme.titleLarge),
                subtitle: Text('New LPN${labelled!.sku != null ? ' · ${labelled!.qtyDisplay ?? labelled!.qty} × ${labelled!.sku}' : ''}. '
                    'Print its label from the web (the load\'s Label button) and put it on the pallet.'),
              ),
            ),
          if (lastExtra != null)
            Align(
              alignment: Alignment.centerLeft,
              child: TextButton.icon(
                key: const Key('labelExtra'),
                onPressed: busy ? null : () => _label(lastExtra!.loadId, lastExtra!.palletId),
                icon: const Icon(Icons.qr_code_2),
                label: Text('Label pallet ${lastExtra!.code}'),
              ),
            ),
          const SizedBox(height: 16),
          if (busy) const LinearProgressIndicator(),
          if (message != null) Card(color: Colors.green.shade50, child: Padding(padding: const EdgeInsets.all(12), child: Text(message!))),
          if (error != null) Card(color: Colors.red.shade50, child: Padding(padding: const EdgeInsets.all(12), child: Text(error!))),
          if (p != null) ...[
            Text('Pallet ${p.scanCode} · load ${p.loadId} (${(p.loadType ?? '').toLowerCase()}, ${(p.loadStatus ?? '').toLowerCase().replaceAll('_', ' ')})',
                style: Theme.of(context).textTheme.titleMedium),
            for (final lot in p.lots)
              Text('${lot.itemQty} × ${lot.sku} · ${lot.lotStatus.toLowerCase()}${lot.holdReasons.isEmpty ? '' : ' · on hold (${lot.holdReasons.join(', ').toLowerCase().replaceAll('_', ' ')})'}'),
            if (p.holdNote != null)
              Card(
                key: const Key('holdNote'),
                color: Colors.orange.shade50,
                child: Padding(padding: const EdgeInsets.all(12), child: Text(p.holdNote!, style: const TextStyle(fontWeight: FontWeight.bold))),
              ),
            const SizedBox(height: 16),
            if (p.step == PalletStep.receive) ...[
              SwitchListTile(
                key: const Key('differs'),
                contentPadding: EdgeInsets.zero,
                title: const Text('Quantity differs'),
                value: differs,
                onChanged: busy ? null : (v) => setState(() => differs = v),
              ),
              if (differs)
                for (final lot in p.lots.where((l) => fields.containsKey(l.id)))
                  Card(
                    child: Padding(
                      padding: const EdgeInsets.all(8),
                      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                        Text('${lot.sku} · ${lot.itemQty} expected', style: const TextStyle(fontWeight: FontWeight.bold)),
                        Row(children: [
                          Expanded(
                              child: TextField(
                                  key: Key('received-${lot.id}'),
                                  controller: fields[lot.id]!.received,
                                  keyboardType: TextInputType.number,
                                  decoration: const InputDecoration(labelText: 'Good'))),
                          const SizedBox(width: 8),
                          Expanded(
                              child: TextField(
                                  key: Key('damaged-${lot.id}'),
                                  controller: fields[lot.id]!.damaged,
                                  keyboardType: TextInputType.number,
                                  decoration: const InputDecoration(labelText: 'Damaged'))),
                        ]),
                        TextField(key: Key('reason-${lot.id}'), controller: fields[lot.id]!.reason, decoration: const InputDecoration(labelText: 'Damage reason')),
                      ]),
                    ),
                  ),
              Row(children: [
                TextButton.icon(
                    onPressed: busy ? null : _takePhoto, icon: const Icon(Icons.photo_camera), label: Text(photo == null ? 'Take photo' : 'Retake photo')),
                if (photo != null) Padding(padding: const EdgeInsets.only(left: 8), child: Image.memory(photo!, height: 48)),
              ]),
              FilledButton(onPressed: busy ? null : _receive, child: const Text('Receive pallet')),
            ],
            if (p.loadType == 'RECEIVING' && (p.step == PalletStep.receive || p.step == PalletStep.putaway) && p.loadStatus != 'COMPLETED') ...[
              const SizedBox(height: 8),
              if (!extra)
                OutlinedButton(key: const Key('unexpected'), onPressed: busy ? null : () => setState(() => extra = true), child: const Text('Unexpected item'))
              else
                Card(
                  child: Padding(
                    padding: const EdgeInsets.all(8),
                    child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                      const Text('Not on the ASN: it goes onto a new pallet', style: TextStyle(fontWeight: FontWeight.bold)),
                      TextField(key: const Key('extraSku'), controller: extraSku, decoration: const InputDecoration(labelText: 'SKU')),
                      TextField(
                          key: const Key('extraQty'), controller: extraQty, keyboardType: TextInputType.number, decoration: const InputDecoration(labelText: 'Quantity')),
                      TextField(key: const Key('extraLot'), controller: extraLot, decoration: const InputDecoration(labelText: 'Lot code (optional)')),
                      const SizedBox(height: 8),
                      Row(children: [
                        TextButton(onPressed: busy ? null : () => setState(() => extra = false), child: const Text('Cancel')),
                        const Spacer(),
                        FilledButton(onPressed: busy ? null : _receiveExtra, child: const Text('Record unexpected item')),
                      ]),
                    ]),
                  ),
                ),
            ],
            if (p.step == PalletStep.putaway) ...[
              if (suggestion != null)
                Text(
                  'Put away in ${suggestion!.name} (${suggestion!.scanCode})'
                  '${suggestion!.storageRegion != null && suggestion!.storageRegion!.isNotEmpty ? ' · ${suggestion!.storageRegion}' : ''}'
                  ' · ${suggestion!.occupied} of ${suggestion!.capacity} used',
                  style: Theme.of(context).textTheme.titleMedium,
                ),
              const SizedBox(height: 8),
              ScanField(key: ValueKey('location-${p.id}'), label: 'Scan the location', enabled: !busy, onSubmitted: _putAway),
            ],
            if (p.step == PalletStep.crossDock) ...[
              Text(p.crossDockSummary ?? 'Cross-dock this pallet', key: const Key('crossDockSummary'), style: Theme.of(context).textTheme.titleMedium),
              const SizedBox(height: 8),
              ScanField(key: ValueKey('lane-${p.id}'), label: 'Scan the cross-dock lane (${p.crossDockLane?.scanCode ?? ''})', enabled: !busy, onSubmitted: _crossDock),
            ],
            if (p.step == PalletStep.none)
              Text(p.storage != null ? 'Already stored in ${p.storage!.name}.' : 'Nothing to do for this pallet.'),
          ],
        ],
      ),
    );
  }
}
