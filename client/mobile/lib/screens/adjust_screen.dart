import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';
import 'package:image_picker/image_picker.dart';

import '../api_models.dart' show AdjustmentReason;
import 'package:mobile/api_models.dart' show ScannedPallet, LotDto;
import '../service.dart';
import 'report_issue_screen.dart' show photoContentType;

/// Adjusts stock with a reason (design.md §16.3): scan the pallet, choose the lot, add or
/// remove a quantity, pick a reason, and add a photo of the damage if there is one to show.
/// Large adjustments wait for a supervisor's approval.
class AdjustScreen extends StatefulWidget {
  const AdjustScreen({super.key, required this.service, this.picker});

  final Service service;
  /// The camera; a fake in tests
  final ImagePicker? picker;

  @override
  State<AdjustScreen> createState() => _AdjustScreenState();
}

class _AdjustScreenState extends State<AdjustScreen> {
  final scan = TextEditingController();
  final qty = TextEditingController();
  final note = TextEditingController();
  final serials = TextEditingController();
  ScannedPallet? pallet;
  LotDto? lot;
  List<AdjustmentReason> reasons = [];
  bool remove = true;
  String? reason;
  String? error;
  bool busy = false;
  Uint8List? photo;
  String photoType = 'image/jpeg';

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
    serials.dispose();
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

  Future<void> _takePhoto() async {
    final picked = await (widget.picker ?? ImagePicker()).pickImage(source: ImageSource.camera, maxWidth: 1600, imageQuality: 80);
    if (picked == null) return;
    final bytes = await picked.readAsBytes();
    setState(() {
      photo = bytes;
      photoType = picked.mimeType ?? photoContentType(picked.name);
    });
  }

  Future<void> _adjust() async {
    final n = int.tryParse(qty.text.trim()) ?? 0;
    setState(() {
      busy = true;
      error = null;
    });
    try {
      final a = await widget.service.adjustLot(lotId: lot!.id, qtyDelta: remove ? -n : n, reasonCode: reason!, note: note.text.trim(),
          serials: serials.text.split(RegExp(r'[\s,]+')).where((s) => s.isNotEmpty).toList());
      // The photo goes with an adjustment made online; a queued one has no id yet (KI-79)
      var photoNote = '';
      if (photo != null) {
        if (a == null) {
          photoNote = '; the photo needs the network, so it wasn\'t sent';
        } else {
          try {
            await widget.service.uploadAdjustmentPhoto(a.id, photo!, photoType);
          } catch (e) {
            photoNote = '; the photo didn\'t upload ($e)';
          }
        }
      }
      if (!mounted) return;
      final message = (a == null
          ? 'Offline: the adjustment is queued'
          : a.status == 'POSTED'
              ? 'Adjusted ${a.sku} by ${a.qtyDelta}: ${a.qtyAfter} now'
              : 'The adjustment of ${a.sku} waits for a supervisor\'s approval') + photoNote;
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
            TextField(
              key: const Key('serials'),
              controller: serials,
              minLines: 1,
              maxLines: 6,
              keyboardType: TextInputType.multiline,
              decoration: const InputDecoration(
                  labelText: 'Serials, if tracked', helperText: 'One for each unit; not needed to remove the whole lot', border: OutlineInputBorder()),
            ),
            const SizedBox(height: 12),
            TextField(controller: note, decoration: const InputDecoration(labelText: 'Note', border: OutlineInputBorder())),
            const SizedBox(height: 12),
            Row(children: [
              OutlinedButton.icon(key: const Key('adjustPhoto'), onPressed: busy ? null : _takePhoto, icon: const Icon(Icons.photo_camera), label: const Text('Take photo')),
              if (photo != null) const Padding(padding: EdgeInsets.only(left: 8), child: Icon(Icons.check_circle, color: Colors.green)),
            ]),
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
