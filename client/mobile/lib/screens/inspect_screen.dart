import 'dart:typed_data';

import 'package:image_picker/image_picker.dart';
import 'package:material_ui/material_ui.dart';

import '../api_models.dart' show QcPending;
import '../service.dart';
import 'report_issue_screen.dart' show photoContentType;

/// QC inspection (design.md §16.4): scan the pallet, choose a lot waiting for QC, pass or fail
/// each checklist item, add a photo if there is something to show, and record it. A pass
/// releases the lot; a fail keeps it on hold (or rejects it, under a REJECT rule).
class InspectScreen extends StatefulWidget {
  const InspectScreen({super.key, required this.service, this.picker});

  final Service service;
  final ImagePicker? picker;

  @override
  State<InspectScreen> createState() => _InspectScreenState();
}

class _InspectScreenState extends State<InspectScreen> {
  final scan = TextEditingController();
  final note = TextEditingController();
  List<QcPending>? waiting;
  QcPending? lot;
  final Map<String, bool> results = {};
  Uint8List? photo;
  String photoType = 'image/jpeg';
  String? error;
  bool busy = false;

  @override
  void dispose() {
    scan.dispose();
    note.dispose();
    super.dispose();
  }

  void _choose(QcPending? p) => setState(() {
        lot = p;
        results.clear();
      });

  Future<void> _find() async {
    setState(() {
      error = null;
      waiting = null;
      lot = null;
    });
    try {
      final pallet = await widget.service.scanPallet(scan.text.trim());
      final found = await widget.service.getQcPending(palletId: pallet.id);
      setState(() {
        waiting = found;
        if (found.isEmpty) error = 'Nothing on pallet ${pallet.scanCode} is waiting for QC';
      });
      if (found.length == 1) _choose(found.first);
    } catch (e) {
      setState(() => error = e.toString());
    }
  }

  Future<void> _takePhoto() async {
    final picked = await (widget.picker ?? ImagePicker()).pickImage(source: ImageSource.camera, maxWidth: 1600, imageQuality: 80);
    if (picked == null) return;
    final bytes = await picked.readAsBytes();
    setState(() {
      photo = bytes;
      photoType = picked.mimeType ?? photoContentType(picked.name);
    });
  }

  Future<void> _record() async {
    setState(() {
      busy = true;
      error = null;
    });
    try {
      final inspection = await widget.service.inspectLot(lotId: lot!.lotId, results: Map.of(results), note: note.text.trim());
      if (photo != null) await widget.service.uploadInspectionPhoto(inspection.id, photo!, photoType);
      if (!mounted) return;
      final message = inspection.result == 'PASS'
          ? '${inspection.sku} passed QC: it can be put away'
          : inspection.adjustmentId != null
              ? '${inspection.sku} failed QC: the stock is rejected'
              : '${inspection.sku} failed QC: it stays on hold';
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
    final p = lot;
    final answered = p != null && p.checklist.every(results.containsKey);
    final failed = results.values.any((v) => !v);
    return Scaffold(
      appBar: AppBar(title: const Text('QC inspection')),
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
              for (final w in waiting!)
                ChoiceChip(label: Text('${w.sku}: ${w.qty}'), selected: p?.lotId == w.lotId, onSelected: (_) => _choose(w)),
            ]),
          ],
          if (p != null) ...[
            const SizedBox(height: 12),
            Text('Inspect ${p.sampleQty} of ${p.qty} ${p.sku}', key: const Key('sample'), style: Theme.of(context).textTheme.titleMedium),
            if (p.onFail == 'REJECT') const Text('A fail rejects the lot.'),
            for (final item in p.checklist)
              Padding(
                padding: const EdgeInsets.only(top: 8),
                child: Row(children: [
                  Expanded(child: Text(item)),
                  SegmentedButton<bool>(
                    key: Key('check-$item'),
                    emptySelectionAllowed: true,
                    segments: const [ButtonSegment(value: true, label: Text('Pass')), ButtonSegment(value: false, label: Text('Fail'))],
                    selected: results.containsKey(item) ? {results[item]!} : <bool>{},
                    onSelectionChanged: (s) => setState(() {
                      if (s.isEmpty) {
                        results.remove(item);
                      } else {
                        results[item] = s.first;
                      }
                    }),
                  ),
                ]),
              ),
            const SizedBox(height: 12),
            TextField(controller: note, decoration: const InputDecoration(labelText: 'Note', border: OutlineInputBorder())),
            const SizedBox(height: 8),
            Row(children: [
              OutlinedButton.icon(onPressed: busy ? null : _takePhoto, icon: const Icon(Icons.photo_camera), label: const Text('Take photo')),
              if (photo != null) const Padding(padding: EdgeInsets.only(left: 8), child: Icon(Icons.check_circle, color: Colors.green)),
            ]),
          ],
          if (error != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(error!, style: const TextStyle(color: Colors.red))),
          const SizedBox(height: 16),
          if (p == null)
            FilledButton(onPressed: _find, child: const Text('Find'))
          else
            FilledButton(
              onPressed: busy || !answered ? null : _record,
              style: failed ? FilledButton.styleFrom(backgroundColor: Colors.red) : null,
              child: Text(failed ? 'Record a fail' : 'Record a pass'),
            ),
        ],
      ),
    );
  }
}
