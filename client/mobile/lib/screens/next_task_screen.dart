import 'package:material_ui/material_ui.dart';
import 'package:mobile/api_models.dart' show WorkTask;
import 'package:mobile/screens/count_screen.dart';
import 'package:mobile/screens/move_screen.dart';
import 'package:mobile/screens/my_day_screen.dart';
import 'package:mobile/screens/pick_screen.dart';
import 'package:mobile/service.dart';

/// "Get next task" (design.md §15.8, §21.1): the server hands out the next piece of work of any
/// kind, claimed for this worker: a pick, move, replenishment, pallet to receive or put away, or
/// count, each done on its own screen. Start, Pause and Skip are recorded on the task; a skipped
/// task goes to others and comes back to this worker after a while. A zone limits the tasks
/// claimed to one storage region, and "Start cluster" takes orders of a CLUSTER wave into
/// scanned totes (§17.6).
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
  String zone = '';

  static const icons = {
    'PICK': Icons.shopping_cart_checkout,
    'MOVE': Icons.open_with,
    'REPLENISH': Icons.low_priority,
    'RECEIVE': Icons.move_to_inbox,
    'PUTAWAY': Icons.shelves,
    'COUNT': Icons.fact_check,
  };

  @override
  void initState() {
    super.initState();
    // The zone this worker chose last time on this handheld (KI-74)
    zone = widget.service.settings.zoneFor(widget.service.userKey);
    _load();
  }

  Future<void> _load() async {
    setState(() {
      loading = true;
      error = null;
    });
    try {
      final next = await widget.service.nextTask(widget.warehouseId, zone: zone);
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

  /// Records the skip or pause on the task, then asks for the next one.
  Future<void> _record(Future<void> Function(int id) action) async {
    final id = task?.taskId;
    if (id == null) return;
    try {
      await action(id);
      await _load();
    } catch (e) {
      setState(() => error = e.toString());
    }
  }

  Future<void> _skip() => _record(widget.service.skipTask);

  Future<void> _pause() => _record(widget.service.pauseTask);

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
      await widget.service.settings.saveZone(widget.service.userKey, value);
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

  /// Opens the task's own screen; the pick, move and count screens start the task themselves.
  Future<void> _start() async {
    final t = task!;
    final id = t.taskId;
    if (id == null) return;
    final nav = Navigator.of(context);
    Widget? screen;
    switch (t.kind) {
      case 'PICK':
        screen = PickScreen(service: widget.service, taskId: id);
      case 'MOVE' || 'REPLENISH':
        screen = MoveTasksScreen(service: widget.service, warehouseId: widget.warehouseId, taskId: id);
      case 'COUNT' when t.countId != null:
        screen = CountScreen(service: widget.service, countId: t.countId!, taskId: id);
    }
    if (screen != null) {
      await nav.push(MaterialPageRoute<bool>(builder: (_) => screen!));
    } else {
      // Receiving and putting away are done on the receive screen, by scanning the pallet.
      try {
        await widget.service.startTask(id);
      } catch (e) {
        setState(() => error = e.toString());
        return;
      }
      await nav.pushNamed('/receive');
    }
    if (mounted) _load();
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
                        const Text('Tasks you skipped come back to you after a few minutes.'),
                        TextButton(onPressed: _load, child: const Text('Check again')),
                        TextButton.icon(
                            key: const Key('indirectFromQueue'),
                            onPressed: () => chooseIndirectWork(context, widget.service),
                            icon: const Icon(Icons.timer),
                            label: const Text('Indirect work')),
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
                              Wrap(spacing: 12, runSpacing: 8, children: [
                                FilledButton(onPressed: _start, child: Text(t.status == 'IN_PROGRESS' ? 'Resume' : 'Start')),
                                if (t.status == 'IN_PROGRESS') OutlinedButton(key: const Key('pauseTask'), onPressed: _pause, child: const Text('Pause')),
                                if (t.toteScanCode == null) OutlinedButton(key: const Key('skipTask'), onPressed: _skip, child: const Text('Skip')),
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
