import 'package:material_ui/material_ui.dart';

import '../components/scan_field.dart';
import '../service.dart';

/// Counting a location (design.md §13, §21.1): scan the location, then for each lot stored there
/// enter the quantity found, and submit. A blind count: the expected quantities aren't shown.
/// Scanning a lot (or its pallet) jumps to its line. Submits go through the offline queue.
/// Pops with true when the count was sent or queued.
class CountScreen extends StatefulWidget {
  const CountScreen({super.key, required this.service, required this.countId, this.taskId});

  final Service service;
  final int countId;

  /// The COUNT task, started when the screen opens
  final int? taskId;

  @override
  State<CountScreen> createState() => _CountScreenState();
}

class _CountLot {
  _CountLot(this.lotId, this.sku, this.name, this.lotScanCode, this.palletScanCode,
      {required this.tracked, required this.expected, required this.serialsOnHand});

  final int lotId;
  final String sku;
  final String? name;
  final String? lotScanCode;
  final String? palletScanCode;

  /// Tracked by serial from receipt (FULL)
  final bool tracked;

  /// Never shown: only to ask for the serials found when the count is off, offline too
  final int expected;
  final int serialsOnHand;
  final TextEditingController serials = TextEditingController();
  final TextEditingController qty = TextEditingController();
  final FocusNode focus = FocusNode();

  List<String> get found => serials.text.split(RegExp(r'[\s,]+')).where((s) => s.isNotEmpty).toList();
  bool needsSerials(int n) => tracked && n > 0 && (n > expected || (n < expected && serialsOnHand > n));
}

class _CountScreenState extends State<CountScreen> {
  String? location;
  String? locationScanCode;
  bool atLocation = false;
  List<_CountLot> lots = [];
  final notes = TextEditingController();
  String? error;
  String? message;
  bool busy = true;
  bool done = false;

  static bool _same(String a, String? b) => b != null && a.trim().toLowerCase() == b.trim().toLowerCase();

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void dispose() {
    for (final l in lots) {
      l.qty.dispose();
      l.serials.dispose();
      l.focus.dispose();
    }
    notes.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    try {
      final count = await widget.service.getCount(widget.countId);
      if (count['status'] != 'PENDING') {
        setState(() => error = 'This count is ${(count['status'] as String).toLowerCase()}');
        return;
      }
      setState(() {
        location = count['storageName'] as String?;
        locationScanCode = count['storageScanCode'] as String?;
        lots = [
          for (final l in (count['lines'] as List<dynamic>).cast<Map<String, dynamic>>())
            _CountLot(l['lotId'] as int, l['sku'] as String, l['name'] as String?, l['lotScanCode'] as String?, l['palletScanCode'] as String?,
                tracked: l['serialTracking'] == 'FULL', expected: (l['expectedQty'] as num).toInt(), serialsOnHand: (l['serialsOnHand'] as num? ?? 0).toInt()),
        ];
      });
      if (widget.taskId != null) await widget.service.startTask(widget.taskId!);
    } catch (e) {
      setState(() => error = e.toString());
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  void _scanLocation(String code) {
    if (!_same(code, locationScanCode)) {
      setState(() => error = 'Wrong location: you scanned $code; go to $location');
      return;
    }
    setState(() {
      atLocation = true;
      error = null;
    });
    if (lots.isNotEmpty) lots.first.focus.requestFocus();
  }

  void _scanLot(String code) {
    final hit = lots.where((l) => _same(code, l.lotScanCode) || _same(code, l.palletScanCode) || _same(code, l.sku)).toList();
    if (hit.isEmpty) {
      setState(() => error = '$code isn\'t one of the lots counted here; tell a supervisor about stock that shouldn\'t be here');
      return;
    }
    setState(() => error = null);
    hit.first.focus.requestFocus();
  }

  Future<void> _submit() async {
    final counted = <int, int>{};
    for (final l in lots) {
      final n = int.tryParse(l.qty.text.trim());
      if (n == null || n < 0) {
        setState(() => error = 'Enter what you found for ${l.sku}${l.lotScanCode == null ? '' : ' (lot ${l.lotScanCode})'}; 0 if none');
        l.focus.requestFocus();
        return;
      }
      counted[l.lotId] = n;
      if (l.needsSerials(n) && l.found.isEmpty) {
        setState(() => error = 'The count of ${l.sku}${l.lotScanCode == null ? '' : ' (lot ${l.lotScanCode})'} is off: check it, and scan the serials you found');
        return;
      }
    }
    setState(() {
      busy = true;
      error = null;
    });
    try {
      final sent = await widget.service.submitCount(widget.countId, counted,
          notes: notes.text, serials: {for (final l in lots) if (l.found.isNotEmpty) l.lotId: l.found});
      setState(() {
        done = true;
        message = sent ? 'Count of $location sent' : 'Count saved offline; it will be sent when the network is back';
      });
    } catch (e) {
      setState(() => error = e.toString());
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: Text(location == null ? 'Count' : 'Count $location')),
      body: busy && location == null
          ? const Center(child: CircularProgressIndicator())
          : ListView(padding: const EdgeInsets.all(16), children: [
              if (done) ...[
                Text(message ?? '', key: const Key('countDone'), style: Theme.of(context).textTheme.titleMedium),
                const SizedBox(height: 16),
                FilledButton(onPressed: () => Navigator.of(context).pop(true), child: const Text('Next task')),
              ] else if (location != null) ...[
                Text('Go to $location', style: Theme.of(context).textTheme.titleLarge),
                const SizedBox(height: 12),
                if (!atLocation)
                  ScanField(key: const Key('scanCountLocation'), label: 'Scan the location', onSubmitted: _scanLocation, enabled: !busy)
                else ...[
                  if (lots.isEmpty) const Text('Nothing should be stored here. Submit to confirm the location is empty.'),
                  if (lots.isNotEmpty) ScanField(key: const Key('scanCountLot'), label: 'Scan a lot or pallet to jump to it', onSubmitted: _scanLot, enabled: !busy),
                  const SizedBox(height: 8),
                  for (final l in lots) ...[
                    Padding(
                      padding: const EdgeInsets.symmetric(vertical: 6),
                      child: TextField(
                        key: Key('counted-${l.lotId}'),
                        controller: l.qty,
                        focusNode: l.focus,
                        enabled: !busy,
                        keyboardType: TextInputType.number,
                        decoration: InputDecoration(
                          labelText: '${l.sku}${l.name == null ? '' : ' ${l.name}'}',
                          helperText: [if (l.lotScanCode != null) 'lot ${l.lotScanCode}', if (l.palletScanCode != null) 'pallet ${l.palletScanCode}'].join(' · '),
                          border: const OutlineInputBorder(),
                        ),
                      ),
                    ),
                    if (l.tracked)
                      Padding(
                        padding: const EdgeInsets.only(bottom: 6),
                        child: TextField(
                          key: Key('serials-${l.lotId}'),
                          controller: l.serials,
                          enabled: !busy,
                          minLines: 1,
                          maxLines: 6,
                          keyboardType: TextInputType.multiline,
                          decoration: const InputDecoration(labelText: 'Serials found', helperText: 'Needed if the count is off', border: OutlineInputBorder()),
                        ),
                      ),
                  ],
                  TextField(key: const Key('countNotes'), controller: notes, enabled: !busy, decoration: const InputDecoration(labelText: 'Notes (optional)')),
                  const SizedBox(height: 16),
                  FilledButton(key: const Key('submitCount'), onPressed: busy ? null : _submit, child: const Text('Submit count')),
                ],
              ],
              if (error != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(error!, key: const Key('countError'), style: const TextStyle(color: Colors.red))),
            ]),
    );
  }
}
