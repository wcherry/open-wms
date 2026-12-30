import 'package:material_ui/material_ui.dart';

import '../api_models.dart' show AdjustmentReason;
import 'package:mobile/api_models.dart' show ScannedPallet, LotDto;
import '../service.dart';

/// Adjusts stock with a reason (design.md §16.3): scan the pallet, choose the lot, add or
/// remove a quantity, pick a reason. Large adjustments wait for a supervisor's approval.
class AdjustScreen extends StatefulWidget {
  const AdjustScreen({super.key, required this.service});

  final Service service;

  @override
  State<AdjustScreen> createState() => _AdjustScreenState();
}

class _AdjustScreenState extends State<AdjustScreen> {
  final scan = TextEditingController();
  final qty = TextEditingController();
  final note = TextEditingController();
  ScannedPallet? pallet;
  LotDto? lot;
  List<AdjustmentReason> reasons = [];
  bool remove = true;
  String? reason;
  String? error;
  bool busy = false;

  @override
  void initState() {
    super.initState();
    widget.service.getAdjustmentReasons().then((r) {
      if (mounted) setState(() => reasons = r);
    }).catchError((Object e) {
      if (mounted) setState(() => error = e.toString());
    });
  }

  @override
  void dispose() {
    scan.dispose();
    qty.dispose();
    note.dispose();
    super.dispose();
  }

  List<AdjustmentReason> get _choices =>
      reasons.where((r) => r.direction == 'BOTH' || r.direction == (remove ? 'OUT' : 'IN')).toList();

  Future<void> _find() async {
    setState(() {
      error = null;
      pallet = null;
      lot = null;
    });
    try {
      final p = await widget.service.scanPallet(scan.text.trim());
      final lots = p.lots.where((l) => l.status == 'STORED' || l.status == 'RECEIVED').toList();
      setState(() {
        pallet = p;
        lot = lots.length == 1 ? lots.first : null;
        if (lots.isEmpty) error = 'Pallet ${p.scanCode} has no received or stored stock';
      });
    } catch (e) {
      setState(() => error = e.toString());
    }
  }

  Future<void> _adjust() async {
    final n = int.tryParse(qty.text.trim()) ?? 0;
    setState(() {
      busy = true;
      error = null;
    });
    try {
      final a = await widget.service.adjustLot(lotId: lot!.id, qtyDelta: remove ? -n : n, reasonCode: reason!, note: note.text.trim());
      if (!mounted) return;
      final message = a == null
          ? 'Offline: the adjustment is queued'
          : a.status == 'POSTED'
              ? 'Adjusted ${a.sku} by ${a.qtyDelta}: ${a.qtyAfter} now'
              : 'The adjustment of ${a.sku} waits for a supervisor\'s approval';
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(message)));
      Navigator.of(context).pop();
    } catch (e) {
      setState(() => error = e.toString());
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final lots = pallet?.lots.where((l) => l.status == 'STORED' || l.status == 'RECEIVED').toList() ?? [];
    final n = int.tryParse(qty.text.trim()) ?? 0;
    return Scaffold(
      appBar: AppBar(title: const Text('Adjust stock')),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          TextField(
            key: const Key('palletScan'),
            controller: scan,
            autofocus: true,
            decoration: const InputDecoration(labelText: 'Scan the pallet', border: OutlineInputBorder()),
            onSubmitted: (_) => _find(),
          ),
          if (lots.isNotEmpty) ...[
            const SizedBox(height: 12),
            Wrap(spacing: 8, children: [
              for (final l in lots)
                ChoiceChip(label: Text('${l.sku}: ${l.itemQty}'), selected: lot?.id == l.id, onSelected: (_) => setState(() => lot = l)),
            ]),
          ],
          if (lot != null) ...[
            const SizedBox(height: 12),
            SegmentedButton<bool>(
              segments: const [ButtonSegment(value: true, label: Text('Remove')), ButtonSegment(value: false, label: Text('Add'))],
              selected: {remove},
              onSelectionChanged: (s) => setState(() {
                remove = s.first;
                reason = null;
              }),
            ),
            const SizedBox(height: 12),
            TextField(
              key: const Key('qty'),
              controller: qty,
              keyboardType: TextInputType.number,
              decoration: const InputDecoration(labelText: 'Quantity', border: OutlineInputBorder()),
              onChanged: (_) => setState(() {}),
            ),
            const SizedBox(height: 12),
            DropdownButtonFormField<String>(
              key: ValueKey('reason-$remove'),
              initialValue: reason,
              decoration: const InputDecoration(labelText: 'Reason', border: OutlineInputBorder()),
              items: [for (final r in _choices) DropdownMenuItem(value: r.code, child: Text(r.description))],
              onChanged: (v) => setState(() => reason = v),
            ),
            const SizedBox(height: 12),
            TextField(controller: note, decoration: const InputDecoration(labelText: 'Note', border: OutlineInputBorder())),
          ],
          if (error != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(error!, style: const TextStyle(color: Colors.red))),
          const SizedBox(height: 16),
          if (pallet == null)
            FilledButton(onPressed: _find, child: const Text('Find'))
          else
            FilledButton(onPressed: busy || lot == null || n <= 0 || reason == null ? null : _adjust, child: const Text('Adjust')),
        ],
      ),
    );
  }
}
