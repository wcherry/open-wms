import 'package:material_ui/material_ui.dart';

import '../api_models.dart' show MoveTask;
import 'package:mobile/api_models.dart' show ScannedPallet, LotDto;
import '../service.dart';

/// Moves stock at once (design.md §16.5): scan the pallet, choose the lot, scan where it goes.
/// Part of a lot is split off onto a new pallet, or onto a pallet scanned in the destination.
class MoveScreen extends StatefulWidget {
  const MoveScreen({super.key, required this.service});

  final Service service;

  @override
  State<MoveScreen> createState() => _MoveScreenState();
}

class _MoveScreenState extends State<MoveScreen> {
  final scan = TextEditingController();
  final qty = TextEditingController();
  final to = TextEditingController();
  final toPallet = TextEditingController();
  ScannedPallet? pallet;
  LotDto? lot;
  String? error;
  /// Recalls in force on the chosen lot: it may only go to quarantine (design.md §18.4).
  String? recallWarning;
  bool busy = false;

  @override
  void dispose() {
    for (final c in [scan, qty, to, toPallet]) {
      c.dispose();
    }
    super.dispose();
  }

  void _choose(LotDto? l) {
    lot = l;
    recallWarning = null;
    qty.text = l == null ? '' : '${l.itemQty}';
    if (l != null) {
      widget.service.lotRecalls(l.id).then((recalls) {
        if (!mounted || lot?.id != l.id || recalls.isEmpty) return;
        setState(() => recallWarning = 'Recalled (${recalls.map((r) => r.recallNumber).join(', ')}): take it to quarantine only');
      }).catchError((_) {});
    }
  }

  Future<void> _find() async {
    setState(() {
      error = null;
      pallet = null;
      _choose(null);
    });
    try {
      final p = await widget.service.scanPallet(scan.text.trim());
      final lots = p.lots.where((l) => l.status == 'STORED').toList();
      setState(() {
        pallet = p;
        _choose(lots.length == 1 ? lots.first : null);
        if (lots.isEmpty) error = 'Pallet ${p.scanCode} has no stored stock';
      });
    } catch (e) {
      setState(() => error = e.toString());
    }
  }

  Future<void> _move() async {
    final n = int.tryParse(qty.text.trim()) ?? 0;
    setState(() {
      busy = true;
      error = null;
    });
    try {
      final r = await widget.service.moveLot(
          lotId: lot!.id, qty: n == lot!.itemQty ? null : n, toStorageScanCode: to.text.trim(), toPalletScanCode: toPallet.text.trim());
      if (!mounted) return;
      final message = r == null ? 'Offline: the move is queued' : 'Moved ${r.lots.map((l) => '${l.qty} ${l.sku}').join(', ')} to ${r.to.name}';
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
    final lots = pallet?.lots.where((l) => l.status == 'STORED').toList() ?? [];
    final n = int.tryParse(qty.text.trim()) ?? 0;
    final ok = lot != null && n > 0 && n <= lot!.itemQty && to.text.trim().isNotEmpty;
    return Scaffold(
      appBar: AppBar(title: const Text('Move stock')),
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
                ChoiceChip(label: Text('${l.sku}: ${l.itemQty}'), selected: lot?.id == l.id, onSelected: (_) => setState(() => _choose(l))),
            ]),
          ],
          if (lot != null) ...[
            const SizedBox(height: 12),
            TextField(
              key: const Key('qty'),
              controller: qty,
              keyboardType: TextInputType.number,
              decoration: InputDecoration(labelText: 'Quantity (of ${lot!.itemQty})', border: const OutlineInputBorder()),
              onChanged: (_) => setState(() {}),
            ),
            const SizedBox(height: 12),
            TextField(
              key: const Key('toScan'),
              controller: to,
              decoration: const InputDecoration(labelText: 'Scan the destination', border: OutlineInputBorder()),
              onChanged: (_) => setState(() {}),
            ),
            if (n > 0 && n < lot!.itemQty) ...[
              const SizedBox(height: 12),
              TextField(
                controller: toPallet,
                decoration: const InputDecoration(labelText: 'Onto pallet (optional)', border: OutlineInputBorder()),
              ),
            ],
          ],
          if (recallWarning != null)
            Padding(
              padding: const EdgeInsets.only(top: 8),
              child: Text(recallWarning!, key: const Key('recallWarning'), style: const TextStyle(color: Colors.red, fontWeight: FontWeight.bold)),
            ),
          if (error != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(error!, style: const TextStyle(color: Colors.red))),
          const SizedBox(height: 16),
          if (pallet == null)
            FilledButton(onPressed: _find, child: const Text('Find'))
          else
            FilledButton(onPressed: busy || !ok ? null : _move, child: const Text('Move')),
        ],
      ),
    );
  }
}

/// The move and replenish task queue (design.md §16.5): claim the next task, take the pallet,
/// scan the destination. Opened from "Get next task" with [taskId], it does that one task
/// (started when it opens) and goes back when it is done.
class MoveTasksScreen extends StatefulWidget {
  const MoveTasksScreen({super.key, required this.service, required this.warehouseId, this.taskId});

  final Service service;
  final int warehouseId;
  final int? taskId;

  @override
  State<MoveTasksScreen> createState() => _MoveTasksScreenState();
}

class _MoveTasksScreenState extends State<MoveTasksScreen> {
  final to = TextEditingController();
  MoveTask? task;
  bool loading = true;
  bool busy = false;
  String? error;

  @override
  void initState() {
    super.initState();
    _next();
  }

  @override
  void dispose() {
    to.dispose();
    super.dispose();
  }

  Future<void> _next() async {
    setState(() {
      loading = true;
      error = null;
      to.clear();
    });
    try {
      final id = widget.taskId;
      final t = id == null ? await widget.service.nextMoveTask(widget.warehouseId) : await widget.service.getMoveTask(id);
      if (t != null) await widget.service.startTask(t.id);
      if (mounted) setState(() => task = t);
    } catch (e) {
      if (mounted) setState(() => error = e.toString());
    } finally {
      if (mounted) setState(() => loading = false);
    }
  }

  Future<void> _confirm() async {
    setState(() {
      busy = true;
      error = null;
    });
    try {
      final done = await widget.service.confirmMoveTask(task!.id, toStorageScanCode: to.text.trim());
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(
          content: Text(done == null ? 'Offline: the confirmation is queued' : 'Task ${done.id} done')));
      if (widget.taskId != null) {
        Navigator.of(context).pop(true);
        return;
      }
      await _next();
    } catch (e) {
      setState(() => error = e.toString());
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final t = task;
    return Scaffold(
      appBar: AppBar(title: const Text('Move tasks')),
      body: loading
          ? const Center(child: CircularProgressIndicator())
          : ListView(padding: const EdgeInsets.all(16), children: [
              if (t == null)
                const Text('No move tasks waiting.')
              else ...[
                Text(t.kind == 'REPLENISH' ? 'Replenish' : 'Move', style: Theme.of(context).textTheme.titleLarge),
                const SizedBox(height: 8),
                Text(t.lotId != null ? '${t.qty ?? ''} ${t.sku ?? ''} from pallet ${t.palletScanCode ?? ''}' : 'Pallet ${t.palletScanCode ?? ''}'),
                Text('From ${t.fromStorageName ?? '?'} (${t.fromStorageScanCode ?? ''})'),
                Text(t.toStorageName == null ? 'To wherever it fits' : 'To ${t.toStorageName} (${t.toStorageScanCode ?? ''})'),
                if (t.note != null && t.note!.isNotEmpty) Text(t.note!),
                const SizedBox(height: 12),
                TextField(
                  key: const Key('toScan'),
                  controller: to,
                  autofocus: true,
                  decoration: const InputDecoration(labelText: 'Scan the destination', border: OutlineInputBorder()),
                  onChanged: (_) => setState(() {}),
                ),
              ],
              if (error != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(error!, style: const TextStyle(color: Colors.red))),
              const SizedBox(height: 16),
              if (t == null)
                FilledButton(onPressed: _next, child: const Text('Check again'))
              else
                FilledButton(onPressed: busy || to.text.trim().isEmpty ? null : _confirm, child: const Text('Done')),
            ]),
    );
  }
}
