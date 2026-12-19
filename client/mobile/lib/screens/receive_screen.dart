import 'dart:typed_data';

import 'package:image_picker/image_picker.dart';
import 'package:material_ui/material_ui.dart';

import '../components/scan_field.dart';
import '../model.dart';
import '../service.dart';
import 'report_issue_screen.dart' show photoContentType;

/// The counts typed for one incoming lot.
class _CountFields {
  _CountFields(PalletLot lot)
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
(List<LotCount>?, String?) readCounts(List<PalletLot> lots, Map<int, ({String received, String damaged, String reason})> typed) {
  final counts = <LotCount>[];
  for (final lot in lots) {
    final t = typed[lot.id];
    if (t == null) continue;
    final received = int.tryParse(t.received.trim().isEmpty ? '0' : t.received.trim());
    final damaged = int.tryParse(t.damaged.trim().isEmpty ? '0' : t.damaged.trim());
    if (received == null || damaged == null || received < 0 || damaged < 0) return (null, '${lot.sku}: counts are whole numbers, 0 or more');
    if (damaged > 0 && t.reason.trim().isEmpty) return (null, '${lot.sku}: say why $damaged are damaged');
    counts.add(LotCount(lotId: lot.id, received: received, damaged: damaged, damageReason: t.reason));
  }
  return (counts, null);
}

/// Receiving: scan a pallet, receive it (counting what arrived when the quantity differs, with a
/// photo if there is damage; design.md §19.2), see where it goes, then scan the location to store
/// it. Stock that wasn't on the ASN is recorded with "Unexpected item".
class ReceiveScreen extends StatefulWidget {
  const ReceiveScreen({super.key, required this.service});

  final Service service;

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
    for (final lot in p?.lots ?? const <PalletLot>[]) {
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
        if (scanned.nextStep == PalletStep.putaway) {
          try {
            suggested = await widget.service.getPutaway(scanned.id);
          } on ApiException catch (e) {
            problem = e.message;
          }
        }
        setState(() {
          if (pallet?.id != scanned.id || scanned.nextStep != PalletStep.receive) _resetCounts(scanned);
          pallet = scanned;
          suggestion = suggested;
          message = null;
          error = problem;
        });
      });

  Future<void> _receive() => _run(() async {
        final p = pallet!;
        List<LotCount>? counts;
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
        final result = await widget.service.receivePallet(p.loadId, p.id, counts: counts);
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
            await widget.service.uploadReceiptPhoto(p.loadId, p.id, photo!, photoType);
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
        final code = await widget.service.receiveExtra(p.loadId, sku: extraSku.text, qty: qty, lotCode: extraLot.text);
        setState(() {
          message = code == null
              ? 'Unexpected $qty × ${extraSku.text.trim()} saved offline; it will be sent when the network is back.'
              : 'Unexpected $qty × ${extraSku.text.trim()} received onto pallet $code: label it, then scan it to put it away.';
          extra = false;
          extraSku.clear();
          extraQty.clear();
          extraLot.clear();
        });
      });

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
          const SizedBox(height: 16),
          if (busy) const LinearProgressIndicator(),
          if (message != null) Card(color: Colors.green.shade50, child: Padding(padding: const EdgeInsets.all(12), child: Text(message!))),
          if (error != null) Card(color: Colors.red.shade50, child: Padding(padding: const EdgeInsets.all(12), child: Text(error!))),
          if (p != null) ...[
            Text('Pallet ${p.scanCode} · load ${p.loadId} (${p.loadType.toLowerCase()}, ${p.loadStatus.toLowerCase().replaceAll('_', ' ')})',
                style: Theme.of(context).textTheme.titleMedium),
            for (final lot in p.lots)
              Text('${lot.itemQty} × ${lot.sku} · ${lot.status.toLowerCase()}${lot.holds.isEmpty ? '' : ' · on hold (${lot.holds.join(', ').toLowerCase().replaceAll('_', ' ')})'}'),
            if (p.holdNote != null)
              Card(
                key: const Key('holdNote'),
                color: Colors.orange.shade50,
                child: Padding(padding: const EdgeInsets.all(12), child: Text(p.holdNote!, style: const TextStyle(fontWeight: FontWeight.bold))),
              ),
            const SizedBox(height: 16),
            if (p.nextStep == PalletStep.receive) ...[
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
            if (p.loadType == 'RECEIVING' && (p.nextStep == PalletStep.receive || p.nextStep == PalletStep.putaway) && p.loadStatus != 'COMPLETED') ...[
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
            if (p.nextStep == PalletStep.putaway) ...[
              if (suggestion != null)
                Text(
                  'Put away in ${suggestion!.name} (${suggestion!.scanCode})'
                  '${suggestion!.region != null && suggestion!.region!.isNotEmpty ? ' · ${suggestion!.region}' : ''}'
                  '${suggestion!.occupied != null ? ' · ${suggestion!.occupied} of ${suggestion!.capacity} used' : ''}',
                  style: Theme.of(context).textTheme.titleMedium,
                ),
              const SizedBox(height: 8),
              ScanField(key: ValueKey('location-${p.id}'), label: 'Scan the location', enabled: !busy, onSubmitted: _putAway),
            ],
            if (p.nextStep == PalletStep.crossDock) ...[
              Text(p.crossDockSummary ?? 'Cross-dock this pallet', key: const Key('crossDockSummary'), style: Theme.of(context).textTheme.titleMedium),
              const SizedBox(height: 8),
              ScanField(key: ValueKey('lane-${p.id}'), label: 'Scan the cross-dock lane (${p.crossDockLane?.scanCode ?? ''})', enabled: !busy, onSubmitted: _crossDock),
            ],
            if (p.nextStep == PalletStep.none)
              Text(p.storage != null ? 'Already stored in ${p.storage!.name}.' : 'Nothing to do for this pallet.'),
          ],
        ],
      ),
    );
  }
}
