import 'package:material_ui/material_ui.dart';

import '../api_models.dart' show Rma, RmaLine;
import '../service.dart';

const conditions = ['SEALED', 'OPENED', 'DAMAGED'];

/// Returns receiving (design.md §18.1): scan the RMA label (or the order number), count each
/// line in with its condition, and optionally scan the returns location. Every line comes in as
/// its own lot, held until it is dispositioned. With no RMA, "No RMA" records the parcel as
/// refused (exception 22); a supervisor can authorize one at the dock instead.
class ReturnReceiveScreen extends StatefulWidget {
  const ReturnReceiveScreen({super.key, required this.service, this.warehouseId = 1});

  final Service service;
  final int warehouseId;

  @override
  State<ReturnReceiveScreen> createState() => _ReturnReceiveScreenState();
}

class _ReturnReceiveScreenState extends State<ReturnReceiveScreen> {
  final scan = TextEditingController();
  final location = TextEditingController();
  final noRmaNote = TextEditingController();
  final Map<int, TextEditingController> qty = {};
  final Map<int, String> condition = {};
  List<Rma>? found;
  Rma? rma;
  bool noRma = false;
  String? error;
  bool busy = false;

  @override
  void dispose() {
    for (final c in [scan, location, noRmaNote, ...qty.values]) {
      c.dispose();
    }
    super.dispose();
  }

  void _choose(Rma? r) => setState(() {
        rma = r;
        condition.clear();
        for (final c in qty.values) {
          c.clear();
        }
      });

  Future<void> _find() async {
    setState(() {
      error = null;
      found = null;
      rma = null;
    });
    try {
      final rmas = await widget.service.lookupRmas(scan.text, warehouseId: widget.warehouseId);
      final open = rmas.where((r) => r.status == 'OPEN' || r.status == 'PARTIALLY_RECEIVED').toList();
      setState(() {
        found = open;
        if (open.isEmpty) error = 'No open RMA for ${scan.text.trim()}. Use "No RMA" if the parcel has none.';
      });
      if (open.length == 1) _choose(open.first);
    } catch (e) {
      setState(() => error = e.toString());
    }
  }

  /// The lines to send, or a problem to show.
  (List<Map<String, Object>>?, String?) _lines(Rma r) {
    final lines = <Map<String, Object>>[];
    for (final l in r.lines) {
      final text = qty[l.id]?.text.trim() ?? '';
      if (text.isEmpty) continue;
      final n = int.tryParse(text);
      if (n == null || n < 0) return (null, '${l.sku}: count in whole numbers');
      if (n == 0) continue;
      final c = condition[l.id];
      if (c == null) return (null, '${l.sku}: choose its condition');
      lines.add({
        'rmaLineId': l.id, 'qty': n, 'condition': c,
        if (location.text.trim().isNotEmpty) 'toStorageScanCode': location.text.trim(),
      });
    }
    return lines.isEmpty ? (null, 'Count at least one line') : (lines, null);
  }

  Future<void> _receive() async {
    final (lines, problem) = _lines(rma!);
    if (problem != null) return setState(() => error = problem);
    setState(() {
      busy = true;
      error = null;
    });
    try {
      final result = await widget.service.receiveReturn(rma!, lines!);
      if (!mounted) return;
      final message = result == null
          ? 'Saved offline; it will be sent when the network is back'
          : 'Received on ${result.rma.rmaNumber}: ${result.receiptIds.length} lots wait for a disposition';
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(message)));
      Navigator.of(context).pop();
    } catch (e) {
      setState(() => error = e.toString());
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> _refuse() async {
    if (noRmaNote.text.trim().isEmpty) return setState(() => error = 'Say what arrived');
    setState(() {
      busy = true;
      error = null;
    });
    try {
      await widget.service.refuseReturn(warehouseId: widget.warehouseId, note: noRmaNote.text, orderNumber: scan.text);
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(const SnackBar(content: Text('Recorded as refused; a supervisor has been told')));
      Navigator.of(context).pop();
    } catch (e) {
      setState(() => error = e.toString());
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Widget _line(RmaLine l) {
    final controller = qty.putIfAbsent(l.id, TextEditingController.new);
    return Padding(
      padding: const EdgeInsets.only(top: 12),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text('${l.sku}: ${l.qtyReceived} of ${l.qtyAuthorized} in', style: Theme.of(context).textTheme.titleSmall),
        const SizedBox(height: 4),
        Row(children: [
          SizedBox(
            width: 100,
            child: TextField(
              key: Key('qty-${l.id}'),
              controller: controller,
              keyboardType: TextInputType.number,
              decoration: const InputDecoration(labelText: 'Count', border: OutlineInputBorder()),
            ),
          ),
          const SizedBox(width: 8),
          Expanded(
            child: Wrap(spacing: 4, children: [
              for (final c in conditions)
                ChoiceChip(
                  key: Key('condition-${l.id}-$c'),
                  label: Text(c[0] + c.substring(1).toLowerCase()),
                  selected: condition[l.id] == c,
                  onSelected: (_) => setState(() => condition[l.id] = c),
                ),
            ]),
          ),
        ]),
      ]),
    );
  }

  @override
  Widget build(BuildContext context) {
    final r = rma;
    return Scaffold(
      appBar: AppBar(title: const Text('Receive a return')),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          TextField(
            key: const Key('rmaScan'),
            controller: scan,
            autofocus: true,
            decoration: const InputDecoration(labelText: 'Scan the RMA label or order number', border: OutlineInputBorder()),
            onSubmitted: (_) => _find(),
          ),
          if ((found?.length ?? 0) > 1) ...[
            const SizedBox(height: 12),
            Wrap(spacing: 8, children: [
              for (final f in found!) ChoiceChip(label: Text(f.rmaNumber), selected: r?.id == f.id, onSelected: (_) => _choose(f)),
            ]),
          ],
          if (r != null) ...[
            const SizedBox(height: 12),
            Text('${r.rmaNumber}${r.customerName != null ? ' · ${r.customerName}' : ''}', key: const Key('rmaTitle'), style: Theme.of(context).textTheme.titleMedium),
            if (r.rmaType == 'RECALL') const Text('Recall return: it stays on hold.', style: TextStyle(color: Colors.red)),
            for (final l in r.lines) _line(l),
            const SizedBox(height: 12),
            TextField(
              key: const Key('returnsLocation'),
              controller: location,
              decoration: const InputDecoration(labelText: 'Returns location (optional)', border: OutlineInputBorder()),
            ),
          ],
          if (noRma && r == null) ...[
            const SizedBox(height: 12),
            const Text('A parcel without an RMA is refused. A supervisor can authorize one at the dock instead.'),
            const SizedBox(height: 8),
            TextField(
              key: const Key('noRmaNote'),
              controller: noRmaNote,
              decoration: const InputDecoration(labelText: 'What arrived', border: OutlineInputBorder()),
            ),
          ],
          if (error != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(error!, style: const TextStyle(color: Colors.red))),
          const SizedBox(height: 16),
          if (r != null)
            FilledButton(onPressed: busy ? null : _receive, child: const Text('Receive'))
          else if (noRma)
            FilledButton(key: const Key('refuse'), onPressed: busy ? null : _refuse, child: const Text('Refuse the return'))
          else ...[
            FilledButton(onPressed: _find, child: const Text('Find')),
            const SizedBox(height: 8),
            OutlinedButton(key: const Key('noRma'), onPressed: () => setState(() => noRma = true), child: const Text('No RMA')),
          ],
        ],
      ),
    );
  }
}
