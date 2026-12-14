import 'package:material_ui/material_ui.dart';

import '../components/scan_field.dart';
import '../model.dart';
import '../service.dart';

/// Receiving: scan a pallet, receive it, see where it goes, then scan the location to store it.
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
          pallet = scanned;
          suggestion = suggested;
          message = null;
          error = problem;
        });
      });

  Future<void> _receive() => _run(() async {
        final queued = widget.service.queue.length;
        final result = await widget.service.receivePallet(pallet!.loadId, pallet!.id);
        if (widget.service.queue.length > queued) {
          // Offline: the receipt waits in the queue; move on to the next pallet.
          setState(() {
            message = result;
            pallet = null;
            suggestion = null;
            round++;
          });
          return;
        }
        await _loadPallet(pallet!.scanCode);
        setState(() => message = result);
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
            if (p.nextStep == PalletStep.receive)
              FilledButton(onPressed: busy ? null : _receive, child: const Text('Receive pallet')),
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
