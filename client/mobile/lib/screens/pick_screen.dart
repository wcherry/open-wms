import 'package:material_ui/material_ui.dart';

import '../api_models.dart' show PickTask;
import '../components/scan_field.dart';
import '../service.dart';

/// Picking one task (design.md §17.3): scan the location, then the item (SKU, GTIN or lot),
/// check the quantity, scan the pallet or tote it goes onto, and confirm. "Short" reports
/// finding less. Confirms go through the offline queue. Pops with true when the task is done.
class PickScreen extends StatefulWidget {
  const PickScreen({super.key, required this.service, required this.taskId});

  final Service service;
  final int taskId;

  @override
  State<PickScreen> createState() => _PickScreenState();
}

enum PickStep { location, item, serials, pallet, done }

class _PickScreenState extends State<PickScreen> {
  PickTask? task;
  PickStep step = PickStep.location;
  String? locationScan;
  String? itemScan;
  final List<String> serials = [];
  String? message;
  String? error;
  bool busy = false;

  static bool _same(String a, String? b) => b != null && a.trim().toLowerCase() == b.trim().toLowerCase();

  /// What to scan at the location: the storage location, or the pallet for stock not put away.
  String get _where => task!.storageScanCode ?? task!.palletScanCode ?? '';

  @override
  void initState() {
    super.initState();
    _run(() async {
      final loaded = await widget.service.getPickTask(widget.taskId);
      setState(() => task = loaded);
      await widget.service.startPickTask(widget.taskId);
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
      if (mounted) setState(() => busy = false);
    }
  }

  void _scanLocation(String code) {
    if (!_same(code, _where)) {
      setState(() => error = 'Wrong location: you scanned $code; go to ${task!.storageName ?? _where}');
      return;
    }
    setState(() {
      locationScan = code;
      error = null;
      step = PickStep.item;
    });
  }

  void _scanItem(String code) {
    // The SKU and lot code are checked here; a GTIN is checked by the server.
    final t = task!;
    final trimmed = code.trim();
    final looksLikeGtin = trimmed.length >= 8 && trimmed.length <= 14 && trimmed.codeUnits.every((c) => c >= 48 && c <= 57);
    if (!_same(code, t.sku) && !_same(code, t.lotScanCode) && !looksLikeGtin) {
      setState(() => error = 'Wrong item: $code isn\'t ${t.sku} or lot ${t.lotScanCode ?? t.lotId}');
      return;
    }
    setState(() {
      itemScan = code;
      error = null;
      step = (t.serialTracking ?? 'NONE') == 'NONE' ? PickStep.pallet : PickStep.serials;
    });
  }

  /// One serial per unit (design.md §16.8); a repeat is refused here, the rest by the server.
  void _scanSerial(String code) {
    final t = task!;
    final s = code.trim();
    if (s.isEmpty) return;
    if (serials.contains(s)) {
      setState(() => error = 'Serial $s was already scanned');
      return;
    }
    setState(() {
      serials.add(s);
      error = null;
      if (serials.length >= (t.groupQty ?? t.qty)) step = PickStep.pallet;
    });
  }

  Future<void> _confirm(String toScanCode) => _run(() async {
        final t = task!;
        final sent = await widget.service
            .confirmPickTask(t.id, locationScan: locationScan!, itemScan: itemScan!, qty: t.groupQty ?? t.qty, toScanCode: toScanCode, serials: serials);
        setState(() {
          step = PickStep.done;
          message = sent ? 'Picked ${t.groupQty ?? t.qtyDisplay ?? t.qty} ${t.sku} onto $toScanCode' : 'Saved offline; it will be sent when the network is back';
        });
      });

  Future<void> _short() async {
    final t = task!;
    final found = TextEditingController(text: '0');
    final reason = TextEditingController();
    final to = TextEditingController();
    var recount = true;
    final ok = await showDialog<bool>(
      context: context,
      builder: (context) => StatefulBuilder(
        builder: (context, setDialog) => AlertDialog(
          title: const Text('Short pick'),
          content: Column(mainAxisSize: MainAxisSize.min, children: [
            TextField(key: const Key('foundQty'), controller: found, keyboardType: TextInputType.number, decoration: InputDecoration(labelText: 'Found (of ${t.qty})')),
            TextField(key: const Key('shortReason'), controller: reason, decoration: const InputDecoration(labelText: 'Reason (e.g. location empty, damaged)')),
            TextField(key: const Key('shortTo'), controller: to, decoration: const InputDecoration(labelText: 'Pallet or tote for what was found')),
            CheckboxListTile(
              value: recount,
              onChanged: (v) => setDialog(() => recount = v ?? false),
              title: const Text('Count the location today'),
            ),
          ]),
          actions: [
            TextButton(onPressed: () => Navigator.pop(context, false), child: const Text('Cancel')),
            FilledButton(onPressed: () => Navigator.pop(context, true), child: const Text('Report short')),
          ],
        ),
      ),
    );
    if (ok != true) return;
    final qty = int.tryParse(found.text.trim());
    if (qty == null || qty < 0 || qty >= t.qty) {
      setState(() => error = 'Found must be 0 to ${t.qty - 1}');
      return;
    }
    if (reason.text.trim().isEmpty) {
      setState(() => error = 'Give a reason for the short pick');
      return;
    }
    await _run(() async {
      final result = await widget.service.shortPickTask(t.id,
          locationScan: locationScan ?? _where, qty: qty, reason: reason.text.trim(), toScanCode: to.text.trim().isEmpty ? null : to.text.trim(), recount: recount);
      setState(() {
        step = PickStep.done;
        message = result == null
            ? 'Short pick saved offline; it will be sent when the network is back'
            : 'Short ${result.shortQty}. ${result.reallocated.isEmpty ? 'No other stock found' : '${result.reallocated.length} new pick(s) from other lots'}'
                '${result.stillShort > 0 ? '; ${result.stillShort} still short' : ''}.';
      });
    });
  }

  @override
  Widget build(BuildContext context) {
    final t = task;
    return Scaffold(
      appBar: AppBar(title: const Text('Pick')),
      body: Padding(
        padding: const EdgeInsets.all(16),
        child: t == null
            ? (error != null ? Text(error!, style: const TextStyle(color: Colors.red)) : const Center(child: CircularProgressIndicator()))
            : ListView(children: [
                Text('Pick ${t.groupQty ?? t.qtyDisplay ?? t.qty} x ${t.sku}', style: Theme.of(context).textTheme.titleLarge),
                if (t.groupQty != null) Text('Batch for ${t.groupOrders} orders: pick the total; packing sorts it', key: const Key('batchNote')),
                if (t.toteScanCode != null)
                  Text('Put it in tote ${t.toteScanCode}', key: const Key('toteNote'), style: const TextStyle(fontWeight: FontWeight.bold)),
                if (t.itemName != null) Text(t.itemName!),
                Text('From ${t.storageName ?? 'pallet ${t.palletScanCode}'}${t.lotScanCode != null ? ', lot ${t.lotScanCode}' : ''}'),
                Text('Load ${t.loadReference ?? t.loadId}${t.orderNumber != null ? ', order ${t.orderNumber}' : ''}'),
                const SizedBox(height: 16),
                if (step == PickStep.location) ScanField(key: const Key('scanLocation'), label: 'Scan the location ($_where)', onSubmitted: _scanLocation, enabled: !busy),
                if (step == PickStep.item) ScanField(key: const Key('scanItem'), label: 'Scan the item or lot', onSubmitted: _scanItem, enabled: !busy),
                if (step == PickStep.serials) ...[
                  Text('Serials: ${serials.length} of ${t.groupQty ?? t.qty}', key: const Key('serialCount')),
                  ScanField(key: const Key('scanSerial'), label: 'Scan each serial', onSubmitted: _scanSerial, enabled: !busy),
                ],
                if (step == PickStep.pallet) ScanField(key: const Key('scanPallet'), label: t.toteScanCode != null ? 'Scan tote ${t.toteScanCode}' : 'Scan the pallet or tote to put ${t.groupQty ?? t.qty} on', onSubmitted: _confirm, enabled: !busy),
                if (error != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(error!, key: const Key('pickError'), style: const TextStyle(color: Colors.red))),
                if (message != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(message!, key: const Key('pickMessage'))),
                const SizedBox(height: 16),
                if (step == PickStep.done)
                  FilledButton(onPressed: () => Navigator.pop(context, true), child: const Text('Next task'))
                else
                  OutlinedButton(onPressed: busy ? null : _short, child: const Text('Short')),
              ]),
      ),
    );
  }
}
