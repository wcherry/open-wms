import 'package:material_ui/material_ui.dart';

import 'package:mobile/api_models.dart' show Pick, ScannedPallet;
import '../service.dart';

/// Puts picked stock back before it ships (KI-67): scan the outbound pallet, choose the pick,
/// scan the location it goes back to. The stock is stored there on a new pallet and the order
/// no longer counts it as picked. Online only; a supervisor's job (MANAGE_OPERATIONS).
class PutBackScreen extends StatefulWidget {
  const PutBackScreen({super.key, required this.service});

  final Service service;

  @override
  State<PutBackScreen> createState() => _PutBackScreenState();
}

class _PutBackScreenState extends State<PutBackScreen> {
  final palletScan = TextEditingController();
  final locationScan = TextEditingController();
  final locationFocus = FocusNode();
  ScannedPallet? pallet;
  List<Pick> picks = [];
  Pick? pick;
  String? error;
  bool busy = false;

  @override
  void dispose() {
    palletScan.dispose();
    locationScan.dispose();
    locationFocus.dispose();
    super.dispose();
  }

  String _message(Object e) {
    if (e is ApiException && e.statusCode == 403) return 'Putting stock back needs a supervisor (manage operations)';
    return e is ApiException ? e.message : e.toString();
  }

  Future<void> _find() async {
    final code = palletScan.text.trim();
    if (code.isEmpty) return;
    setState(() {
      error = null;
      pallet = null;
      picks = [];
      pick = null;
    });
    try {
      final p = await widget.service.scanPallet(code);
      if (p.loadId == null || p.loadType != 'SHIPPING') {
        setState(() => error = 'Pallet ${p.scanCode} isn\'t an outbound pallet');
        return;
      }
      final all = await widget.service.loadPicks(p.loadId!);
      final mine = all.where((x) => x.status == 'PICKED' && x.palletScanCode == p.scanCode).toList();
      setState(() {
        pallet = p;
        picks = mine;
        pick = mine.length == 1 ? mine.first : null;
        if (mine.isEmpty) error = 'Nothing picked is on pallet ${p.scanCode}';
      });
      if (mine.length == 1) locationFocus.requestFocus();
    } catch (e) {
      setState(() => error = _message(e));
    }
  }

  Future<void> _putBack() async {
    final to = locationScan.text.trim();
    if (pick == null || to.isEmpty || busy) return;
    setState(() {
      busy = true;
      error = null;
    });
    try {
      final done = await widget.service.unpick(pick!.loadId, pick!.id, to);
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text('Put ${done.qty} × ${done.sku} back in $to')));
      Navigator.of(context).pop();
    } catch (e) {
      setState(() => error = _message(e));
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Put back picked stock')),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          TextField(
            key: const Key('outboundPallet'),
            controller: palletScan,
            autofocus: true,
            decoration: const InputDecoration(labelText: 'Scan the outbound pallet', border: OutlineInputBorder()),
            onSubmitted: (_) => _find(),
          ),
          if (picks.isNotEmpty) ...[
            const SizedBox(height: 12),
            Wrap(spacing: 8, runSpacing: 8, children: [
              for (final p in picks)
                ChoiceChip(
                  key: ValueKey('pick-${p.id}'),
                  label: Text('${p.sku}: ${p.qty}'),
                  selected: pick?.id == p.id,
                  onSelected: (_) {
                    setState(() => pick = p);
                    locationFocus.requestFocus();
                  },
                ),
            ]),
          ],
          if (pick != null) ...[
            const SizedBox(height: 12),
            TextField(
              key: const Key('backTo'),
              controller: locationScan,
              focusNode: locationFocus,
              decoration: const InputDecoration(labelText: 'Scan the location it goes back to', border: OutlineInputBorder()),
              onChanged: (_) => setState(() {}),
              onSubmitted: (_) => _putBack(),
            ),
          ],
          if (error != null)
            Padding(padding: const EdgeInsets.only(top: 8), child: Text(error!, key: const Key('putBackError'), style: const TextStyle(color: Colors.red))),
          const SizedBox(height: 16),
          if (pick == null)
            FilledButton(onPressed: _find, child: const Text('Find'))
          else
            FilledButton(onPressed: busy || locationScan.text.trim().isEmpty ? null : _putBack, child: const Text('Put back')),
        ],
      ),
    );
  }
}
