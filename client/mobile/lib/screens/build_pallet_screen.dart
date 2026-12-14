import 'package:material_ui/material_ui.dart';

import '../api_models.dart' show ContainerView;
import '../service.dart';

/// Builds a pallet of cases (design.md §16.7): scan the pallet's LPN, then each case, tote or
/// carton that goes on it. Online only.
class BuildPalletScreen extends StatefulWidget {
  const BuildPalletScreen({super.key, required this.service});

  final Service service;

  @override
  State<BuildPalletScreen> createState() => _BuildPalletScreenState();
}

class _BuildPalletScreenState extends State<BuildPalletScreen> {
  final palletScan = TextEditingController();
  final caseScan = TextEditingController();
  final caseFocus = FocusNode();
  ContainerView? pallet;
  String? error;
  bool busy = false;

  @override
  void dispose() {
    palletScan.dispose();
    caseScan.dispose();
    caseFocus.dispose();
    super.dispose();
  }

  Future<void> _findPallet() async {
    setState(() => error = null);
    try {
      final p = await widget.service.getContainer(palletScan.text);
      setState(() {
        pallet = p;
        if (p.containerType != 'PALLET') error = '${p.lpn} is a ${p.containerType.toLowerCase()}, not a pallet';
      });
      caseFocus.requestFocus();
    } catch (e) {
      setState(() => error = e.toString());
    }
  }

  Future<void> _add() async {
    final code = caseScan.text.trim();
    if (code.isEmpty || pallet == null) return;
    setState(() {
      busy = true;
      error = null;
    });
    try {
      final p = await widget.service.nestContainer(code, pallet!.lpn);
      setState(() => pallet = p);
      caseScan.clear();
    } catch (e) {
      setState(() => error = e.toString());
    } finally {
      if (mounted) setState(() => busy = false);
      caseFocus.requestFocus();
    }
  }

  @override
  Widget build(BuildContext context) {
    final p = pallet;
    return Scaffold(
      appBar: AppBar(title: const Text('Build pallet')),
      body: ListView(padding: const EdgeInsets.all(16), children: [
        TextField(
          key: const Key('palletLpn'),
          controller: palletScan,
          autofocus: true,
          decoration: const InputDecoration(labelText: 'Scan the pallet LPN', border: OutlineInputBorder()),
          onSubmitted: (_) => _findPallet(),
        ),
        if (p != null && p.containerType == 'PALLET') ...[
          const SizedBox(height: 12),
          Text('${p.lpn}: ${p.children.length} on it, ${p.totalQty} units${p.storageName == null ? '' : ' in ${p.storageName}'}'),
          for (final c in p.children) Text('• ${c.lpn} (${c.containerType.toLowerCase()}, ${c.totalQty})'),
          const SizedBox(height: 12),
          TextField(
            key: const Key('caseLpn'),
            controller: caseScan,
            focusNode: caseFocus,
            enabled: !busy,
            decoration: const InputDecoration(labelText: 'Scan a case, tote or carton', border: OutlineInputBorder()),
            onSubmitted: (_) => _add(),
          ),
        ],
        if (error != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(error!, style: const TextStyle(color: Colors.red))),
        const SizedBox(height: 16),
        if (p == null) FilledButton(onPressed: _findPallet, child: const Text('Find')) else FilledButton(onPressed: busy ? null : _add, child: const Text('Add')),
      ]),
    );
  }
}
