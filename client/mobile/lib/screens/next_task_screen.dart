import 'package:material_ui/material_ui.dart';
import 'package:mobile/api_models.dart' show WorkTask;
import 'package:mobile/screens/pick_screen.dart';
import 'package:mobile/service.dart';

/// "Get next task" (design.md §15.8, §17.3): the server hands out the next pick (claimed for
/// this worker and done on the pick screen), pallet to receive or put away, or count; the
/// worker does it or skips to another. A zone limits the picks claimed to one storage region,
/// and "Start cluster" takes orders of a CLUSTER wave into scanned totes (§17.6).
class NextTaskScreen extends StatefulWidget {
  const NextTaskScreen({super.key, required this.service, required this.warehouseId});

  final Service service;
  final int warehouseId;

  @override
  State<NextTaskScreen> createState() => _NextTaskScreenState();
}

class _NextTaskScreenState extends State<NextTaskScreen> {
  WorkTask? task;
  bool loading = true;
  bool none = false;
  String? error;
  final List<String> skipped = [];
  String zone = '';

  static const icons = {
    'PICK': Icons.shopping_cart_checkout,
    'RECEIVE': Icons.move_to_inbox,
    'PUTAWAY': Icons.shelves,
    'COUNT': Icons.fact_check,
  };

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    setState(() {
      loading = true;
      error = null;
    });
    try {
      final next = await widget.service.nextTask(widget.warehouseId, skip: skipped, zone: zone);
      setState(() {
        task = next;
        none = next == null;
      });
    } catch (e) {
      setState(() => error = e.toString());
    } finally {
      setState(() => loading = false);
    }
  }

  void _skip() {
    if (task != null) skipped.add(task!.key);
    _load();
  }

  Future<void> _editZone() async {
    final field = TextEditingController(text: zone);
    final value = await showDialog<String>(
      context: context,
      builder: (context) => AlertDialog(
        title: const Text('My zone'),
        content: TextField(key: const Key('zone'), controller: field, decoration: const InputDecoration(labelText: 'Storage region; empty for all')),
        actions: [
          TextButton(onPressed: () => Navigator.pop(context), child: const Text('Cancel')),
          FilledButton(onPressed: () => Navigator.pop(context, field.text.trim()), child: const Text('Save')),
        ],
      ),
    );
    if (value != null) {
      setState(() => zone = value);
      _load();
    }
  }

  Future<void> _startCluster() async {
    final field = TextEditingController();
    final totes = await showDialog<List<String>>(
      context: context,
      builder: (context) => AlertDialog(
        title: const Text('Start cluster'),
        content: TextField(
          key: const Key('totes'),
          controller: field,
          maxLines: 4,
          decoration: const InputDecoration(labelText: 'Scan the empty totes, one per line'),
        ),
        actions: [
          TextButton(onPressed: () => Navigator.pop(context), child: const Text('Cancel')),
          FilledButton(
            onPressed: () => Navigator.pop(context, field.text.replaceAll(',', '\n').replaceAll(' ', '\n').split('\n').map((t) => t.trim()).where((t) => t.isNotEmpty).toList()),
            child: const Text('Start'),
          ),
        ],
      ),
    );
    if (totes == null || totes.isEmpty || !mounted) return;
    try {
      final cluster = await widget.service.startCluster(widget.warehouseId, totes);
      if (!mounted) return;
      final text = cluster.totes.isEmpty
          ? 'No cluster wave has orders waiting'
          : cluster.totes.map((t) => '${t.toteScanCode}: order ${t.orderNumber}').join('\n');
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(text, key: const Key('clusterResult'))));
      _load();
    } catch (e) {
      setState(() => error = e.toString());
    }
  }

  void _start() {
    final t = task!;
    if (t.kind == 'PICK' && t.taskId != null) {
      Navigator.of(context)
          .push(MaterialPageRoute<bool>(builder: (_) => PickScreen(service: widget.service, taskId: t.taskId!)))
          .then((_) => _load());
    } else if (t.kind == 'RECEIVE' || t.kind == 'PUTAWAY') {
      Navigator.of(context).pushNamed('/receive').then((_) => _load());
    } else {
      // Counts are entered in the web app for now; the task stays until done there.
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text('Go to ${t.location ?? 'the location'} and scan ${t.scanCode ?? ''}')));
    }
  }

  @override
  Widget build(BuildContext context) {
    final t = task;
    return Scaffold(
      appBar: AppBar(title: const Text('Next task'), actions: [
        TextButton.icon(key: const Key('zoneButton'), onPressed: _editZone, icon: const Icon(Icons.place), label: Text(zone.isEmpty ? 'All zones' : zone)),
        IconButton(key: const Key('clusterButton'), tooltip: 'Start cluster', onPressed: _startCluster, icon: const Icon(Icons.shopping_basket)),
      ]),
      body: Padding(
        padding: const EdgeInsets.all(16),
        child: loading
            ? const Center(child: CircularProgressIndicator())
            : error != null
                ? Column(children: [Text(error!, style: const TextStyle(color: Colors.red)), TextButton(onPressed: _load, child: const Text('Try again'))])
                : none
                    ? Column(children: [
                        const Text('Nothing to do right now.', key: Key('noTask')),
                        if (skipped.isNotEmpty)
                          TextButton(
                            onPressed: () {
                              skipped.clear();
                              _load();
                            },
                            child: const Text('Show skipped tasks again'),
                          ),
                      ])
                    : Card(
                        child: Padding(
                          padding: const EdgeInsets.all(16),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              Row(children: [
                                Icon(icons[t!.kind] ?? Icons.work),
                                const SizedBox(width: 8),
                                Expanded(child: Text(t.title, style: Theme.of(context).textTheme.titleLarge)),
                              ]),
                              const SizedBox(height: 8),
                              Text(t.detail),
                              if (t.location != null) Text('Where: ${t.location}'),
                              if (t.scanCode != null) Text('Scan: ${t.scanCode}'),
                              const SizedBox(height: 16),
                              Row(children: [
                                FilledButton(onPressed: _start, child: const Text('Start')),
                                const SizedBox(width: 12),
                                OutlinedButton(onPressed: _skip, child: const Text('Skip')),
                                const SizedBox(width: 12),
                                TextButton(onPressed: _load, child: const Text('Done, next')),
                              ]),
                            ],
                          ),
                        ),
                      ),
      ),
    );
  }
}
