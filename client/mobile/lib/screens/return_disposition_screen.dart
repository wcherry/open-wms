import 'package:material_ui/material_ui.dart';

import '../api_models.dart' show ReturnPending;
import '../service.dart';

const dispositions = ['RESTOCK', 'QUARANTINE', 'REFURBISH', 'RETURN_TO_VENDOR', 'DISPOSE'];

String words(String s) => s.isEmpty ? s : (s[0] + s.substring(1).toLowerCase()).replaceAll('_', ' ');

/// Returns disposition (design.md §18.2): scan the pallet, choose a returned lot, answer the
/// return checklist, and decide all of it, or split it into parts with a disposition each.
class ReturnDispositionScreen extends StatefulWidget {
  const ReturnDispositionScreen({super.key, required this.service});

  final Service service;

  @override
  State<ReturnDispositionScreen> createState() => _ReturnDispositionScreenState();
}

class _Part {
  _Part(int qty) : qty = TextEditingController(text: qty > 0 ? '$qty' : '');
  final TextEditingController qty;
  String? disposition;
  String? gradedSku;
}

class _ReturnDispositionScreenState extends State<ReturnDispositionScreen> {
  final scan = TextEditingController();
  final note = TextEditingController();
  List<ReturnPending>? waiting;
  ReturnPending? lot;
  final Map<String, bool> checklist = {};
  final List<_Part> parts = [];
  String? error;
  bool busy = false;

  @override
  void dispose() {
    for (final c in [scan, note, ...parts.map((p) => p.qty)]) {
      c.dispose();
    }
    super.dispose();
  }

  void _choose(ReturnPending? p) => setState(() {
        lot = p;
        checklist.clear();
        parts
          ..clear()
          ..add(_Part(p?.qty ?? 0));
      });

  Future<void> _find() async {
    setState(() {
      error = null;
      waiting = null;
      lot = null;
    });
    try {
      final found = await widget.service.returnsPending(pallet: scan.text);
      setState(() {
        waiting = found;
        if (found.isEmpty) error = 'Nothing on ${scan.text.trim()} is waiting for a disposition';
      });
      if (found.length == 1) _choose(found.first);
    } catch (e) {
      setState(() => error = e.toString());
    }
  }

  (List<Map<String, Object>>?, String?) _parts(ReturnPending p) {
    final out = <Map<String, Object>>[];
    var total = 0;
    for (final (i, part) in parts.indexed) {
      final n = int.tryParse(part.qty.text.trim());
      if (n == null || n <= 0) return (null, 'Part ${i + 1}: a whole number above 0');
      if (part.disposition == null) return (null, 'Part ${i + 1}: choose what happens to it');
      total += n;
      out.add({'qty': n, 'disposition': part.disposition!, if (part.gradedSku != null) 'gradedSku': part.gradedSku!});
    }
    if (total > p.qty) return (null, 'The parts add up to $total, more than ${p.qty}');
    return (out, null);
  }

  Future<void> _record() async {
    final (body, problem) = _parts(lot!);
    if (problem != null) return setState(() => error = problem);
    setState(() {
      busy = true;
      error = null;
    });
    try {
      final r = await widget.service.decideReturn(lot!, body!, Map.of(checklist), note: note.text);
      if (!mounted) return;
      final message = r == null
          ? 'Saved offline; it will be sent when the network is back'
          : 'Recorded ${r.dispositions.length} dispositions${r.rmaClosed ? '; the RMA is closed' : ''}'
              '${r.putaway.isNotEmpty ? '. Put away at ${r.putaway.first.storageName}' : ''}';
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(message)));
      Navigator.of(context).pop();
    } catch (e) {
      setState(() => error = e.toString());
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Widget _part(ReturnPending p, int i, _Part part) {
    final options = dispositions.where((d) => d != 'RESTOCK' || p.canRestock);
    return Padding(
      padding: const EdgeInsets.only(top: 12),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Row(children: [
          SizedBox(
            width: 100,
            child: TextField(
              key: Key('partQty-$i'),
              controller: part.qty,
              keyboardType: TextInputType.number,
              decoration: InputDecoration(labelText: 'Part ${i + 1}', border: const OutlineInputBorder()),
            ),
          ),
          if (parts.length > 1)
            IconButton(
              tooltip: 'Remove part ${i + 1}',
              icon: const Icon(Icons.delete),
              onPressed: () => setState(() => parts.removeAt(i).qty.dispose()),
            ),
        ]),
        Wrap(spacing: 4, children: [
          for (final d in options)
            ChoiceChip(key: Key('disposition-$i-$d'), label: Text(words(d)), selected: part.disposition == d, onSelected: (_) => setState(() => part.disposition = d)),
        ]),
        if (part.disposition == 'RESTOCK' && p.gradedSkus.isNotEmpty)
          Wrap(spacing: 4, children: [
            ChoiceChip(label: Text('As ${p.sku}'), selected: part.gradedSku == null, onSelected: (_) => setState(() => part.gradedSku = null)),
            for (final g in p.gradedSkus)
              ChoiceChip(key: Key('graded-$i-$g'), label: Text('As $g'), selected: part.gradedSku == g, onSelected: (_) => setState(() => part.gradedSku = g)),
          ]),
      ]),
    );
  }

  @override
  Widget build(BuildContext context) {
    final p = lot;
    final answered = p != null && p.checklist.every(checklist.containsKey);
    return Scaffold(
      appBar: AppBar(title: const Text('Decide a return')),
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
          if ((waiting?.length ?? 0) > 1) ...[
            const SizedBox(height: 12),
            Wrap(spacing: 8, children: [
              for (final w in waiting!) ChoiceChip(label: Text('${w.sku}: ${w.qty}'), selected: p?.lotId == w.lotId, onSelected: (_) => _choose(w)),
            ]),
          ],
          if (p != null) ...[
            const SizedBox(height: 12),
            Text('${p.qty} ${p.sku} from ${p.rmaNumber}', key: const Key('lotTitle'), style: Theme.of(context).textTheme.titleMedium),
            Text('${words(p.returnReason)}, ${words(p.condition).toLowerCase()}'),
            if (!p.canRestock) const Text('Recalled stock is never restocked.', style: TextStyle(color: Colors.red)),
            for (final item in p.checklist)
              Padding(
                padding: const EdgeInsets.only(top: 8),
                child: Row(children: [
                  Expanded(child: Text(item)),
                  SegmentedButton<bool>(
                    key: Key('check-$item'),
                    emptySelectionAllowed: true,
                    segments: const [ButtonSegment(value: true, label: Text('Pass')), ButtonSegment(value: false, label: Text('Fail'))],
                    selected: checklist.containsKey(item) ? {checklist[item]!} : <bool>{},
                    onSelectionChanged: (s) => setState(() {
                      if (s.isEmpty) {
                        checklist.remove(item);
                      } else {
                        checklist[item] = s.first;
                      }
                    }),
                  ),
                ]),
              ),
            for (final (i, part) in parts.indexed) _part(p, i, part),
            TextButton(key: const Key('split'), onPressed: () => setState(() => parts.add(_Part(0))), child: const Text('Split off a part')),
            TextField(controller: note, decoration: const InputDecoration(labelText: 'Note', border: OutlineInputBorder())),
          ],
          if (error != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(error!, style: const TextStyle(color: Colors.red))),
          const SizedBox(height: 16),
          if (p == null)
            FilledButton(onPressed: _find, child: const Text('Find'))
          else
            FilledButton(onPressed: busy || !answered ? null : _record, child: const Text('Record disposition')),
        ],
      ),
    );
  }
}
