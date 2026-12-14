import 'package:material_ui/material_ui.dart';

import '../api_models.dart' show KitWorkOrder;
import '../service.dart';

/// Completes kit builds (design.md §16.9): the work orders whose components are all at their
/// assembly location; scan the location to complete one. The components are brought there by
/// Move tasks. Online only.
class KitBuildScreen extends StatefulWidget {
  const KitBuildScreen({super.key, required this.service, required this.warehouseId});

  final Service service;
  final int warehouseId;

  @override
  State<KitBuildScreen> createState() => _KitBuildScreenState();
}

class _KitBuildScreenState extends State<KitBuildScreen> {
  final scan = TextEditingController();
  List<KitWorkOrder>? orders;
  KitWorkOrder? chosen;
  String? error;
  String? message;
  bool busy = false;

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void dispose() {
    scan.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    try {
      final list = await widget.service.getKitBuilds(widget.warehouseId);
      if (mounted) setState(() => orders = list);
    } catch (e) {
      if (mounted) setState(() => error = e.toString());
    }
  }

  Future<void> _complete() async {
    final w = chosen!;
    setState(() {
      busy = true;
      error = null;
    });
    try {
      final done = await widget.service.completeKitBuild(w.id, scan.text);
      setState(() {
        message = '${done.direction == 'BUILD' ? 'Built' : 'Broke'} ${done.qty} ${done.kitSku}';
        chosen = null;
        scan.clear();
      });
      await _load();
    } catch (e) {
      setState(() => error = e.toString());
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final list = orders;
    final w = chosen;
    return Scaffold(
      appBar: AppBar(title: const Text('Kit builds')),
      body: ListView(padding: const EdgeInsets.all(16), children: [
        if (message != null) Text(message!, key: const Key('kitMessage')),
        if (list == null && error == null) const Center(child: CircularProgressIndicator()),
        if (list != null && list.isEmpty && w == null) const Text('No kit builds ready.'),
        if (w == null && list != null)
          for (final o in list)
            ListTile(
              title: Text('${o.direction == 'BUILD' ? 'Build' : 'Break'} ${o.qty} ${o.kitSku}'),
              subtitle: Text('At ${o.assemblyName} (${o.assemblyScanCode})'),
              onTap: () => setState(() {
                chosen = o;
                message = null;
              }),
            ),
        if (w != null) ...[
          Text('${w.direction == 'BUILD' ? 'Build' : 'Break'} ${w.qty} ${w.kitSku}', style: Theme.of(context).textTheme.titleLarge),
          for (final l in w.lines) Text('${l.sku}: ${l.atAssembly} of ${l.needed} there'),
          const SizedBox(height: 12),
          TextField(
            key: const Key('assemblyScan'),
            controller: scan,
            autofocus: true,
            decoration: InputDecoration(labelText: 'Scan ${w.assemblyName}', border: const OutlineInputBorder()),
            onChanged: (_) => setState(() {}),
          ),
          const SizedBox(height: 12),
          FilledButton(onPressed: busy || scan.text.trim().isEmpty ? null : _complete, child: const Text('Complete')),
        ],
        if (error != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(error!, style: const TextStyle(color: Colors.red))),
      ]),
    );
  }
}
