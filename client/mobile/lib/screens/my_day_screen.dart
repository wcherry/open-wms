import 'package:material_ui/material_ui.dart';
import 'package:mobile/api_models.dart' show IndirectActivity, MyDay;
import 'package:mobile/service.dart';

/// The activities that aren't tasks, as the server knows them, with how they read.
const indirectActivities = {
  'MEETING': 'Meeting',
  'TRAINING': 'Training',
  'CLEANING': 'Cleaning',
  'EQUIPMENT': 'Equipment',
  'WAITING': 'Waiting for work',
  'BREAK': 'Break',
  'OTHER': 'Other',
};

/// "1 h 5 min", "12 min" or "40 s".
String duration(num? seconds) {
  if (seconds == null) return '–';
  final s = seconds.round();
  if (s < 60) return '$s s';
  final minutes = (s / 60).round();
  if (minutes < 60) return '$minutes min';
  return '${minutes ~/ 60} h${minutes % 60 == 0 ? '' : ' ${minutes % 60} min'}';
}

/// Asks which indirect work the worker is starting, and starts it (design.md §21.2). Their task
/// in progress is paused; the activity ends when they start a task. Returns what was started,
/// or null when they cancelled or it was saved offline.
Future<IndirectActivity?> chooseIndirectWork(BuildContext context, Service service) async {
  final messenger = ScaffoldMessenger.of(context);
  final activity = await showDialog<String>(
    context: context,
    builder: (context) => SimpleDialog(
      title: const Text('Indirect work'),
      children: [
        for (final e in indirectActivities.entries)
          SimpleDialogOption(key: Key('activity-${e.key}'), onPressed: () => Navigator.pop(context, e.key), child: Text(e.value)),
      ],
    ),
  );
  if (activity == null) return null;
  try {
    final started = await service.startIndirect(activity);
    messenger.hideCurrentSnackBar();
    messenger.showSnackBar(SnackBar(
        content: Text(started == null
            ? '${indirectActivities[activity]} saved offline; it is sent when the network is back'
            : '${indirectActivities[activity]} started. It ends when you start your next task.')));
    return started;
  } catch (e) {
    messenger.showSnackBar(SnackBar(content: Text(e.toString())));
    return null;
  }
}

/// "My day" (design.md §21.2): the worker's own numbers so far, their indirect work, and the
/// tasks they finished. Personal feedback only: no one else's numbers are shown.
class MyDayScreen extends StatefulWidget {
  const MyDayScreen({super.key, required this.service});

  final Service service;

  @override
  State<MyDayScreen> createState() => _MyDayScreenState();
}

class _MyDayScreenState extends State<MyDayScreen> {
  MyDay? day;
  String? error;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      final d = await widget.service.getMyDay();
      setState(() {
        day = d;
        error = null;
      });
    } catch (e) {
      setState(() => error = e.toString());
    }
  }

  Future<void> _end(int id) async {
    try {
      await widget.service.endIndirect(id);
    } catch (e) {
      setState(() => error = e.toString());
    }
    await _load();
  }

  Future<void> _startIndirect() async {
    await chooseIndirectWork(context, widget.service);
    await _load();
  }

  Widget _stat(String label, String value, {Key? key}) => Expanded(
        child: Card(
          child: Padding(
            padding: const EdgeInsets.all(12),
            child: Column(children: [
              Text(value, key: key, style: Theme.of(context).textTheme.headlineSmall),
              Text(label, textAlign: TextAlign.center),
            ]),
          ),
        ),
      );

  @override
  Widget build(BuildContext context) {
    final d = day;
    return Scaffold(
      appBar: AppBar(title: const Text('My day'), actions: [IconButton(onPressed: _load, icon: const Icon(Icons.refresh))]),
      body: error != null && d == null
          ? Padding(padding: const EdgeInsets.all(16), child: Text(error!, style: const TextStyle(color: Colors.red)))
          : d == null
              ? const Center(child: CircularProgressIndicator())
              : RefreshIndicator(
                  onRefresh: _load,
                  child: ListView(padding: const EdgeInsets.all(12), children: [
                    if (error != null) Text(error!, style: const TextStyle(color: Colors.red)),
                    Text(
                      d.clockedInAt == null
                          ? 'You are not clocked in.'
                          : 'Clocked in at ${TimeOfDay.fromDateTime(d.clockedInAt!.toLocal()).format(context)}',
                      key: const Key('clockedIn'),
                    ),
                    const SizedBox(height: 8),
                    if (d.activity != null)
                      Card(
                        color: Theme.of(context).colorScheme.secondaryContainer,
                        child: ListTile(
                          leading: const Icon(Icons.timer),
                          title: Text(indirectActivities[d.activity!.activity] ?? d.activity!.activity, key: const Key('currentActivity')),
                          subtitle: Text('Since ${TimeOfDay.fromDateTime(d.activity!.startedAt.toLocal()).format(context)}'),
                          trailing: FilledButton(key: const Key('endActivity'), onPressed: () => _end(d.activity!.id), child: const Text('End')),
                        ),
                      )
                    else
                      OutlinedButton.icon(
                          key: const Key('startIndirect'), onPressed: _startIndirect, icon: const Icon(Icons.timer), label: const Text('Indirect work')),
                    const SizedBox(height: 8),
                    Row(children: [
                      _stat('tasks', '${d.today.tasks}', key: const Key('tasksToday')),
                      _stat('units', '${d.today.units}'),
                      _stat('of standard', d.today.performance == null ? '–' : '${d.today.performance!.round()}%', key: const Key('performanceToday')),
                    ]),
                    Text(
                      'On tasks ${duration(d.today.directSeconds)} · indirect ${duration(d.today.indirectSeconds)} · clocked ${duration(d.today.clockedSeconds)}',
                      key: const Key('summary'),
                    ),
                    if (d.today.shorts + d.today.refusedScans > 0)
                      Text('${d.today.shorts} short, ${d.today.refusedScans} scans to redo', style: TextStyle(color: Theme.of(context).colorScheme.error)),
                    const SizedBox(height: 12),
                    Text('Finished today', style: Theme.of(context).textTheme.titleMedium),
                    if (d.finished.isEmpty) const Text('Nothing yet.'),
                    for (final t in d.finished)
                      ListTile(
                        dense: true,
                        title: Text(t.title),
                        subtitle: Text(t.actualSeconds == null
                            ? 'not timed'
                            : '${duration(t.actualSeconds)} of ${duration(t.standardSeconds)}${t.status == 'SHORT' ? ' · short' : ''}'),
                        trailing: t.finishedAt == null ? null : Text(TimeOfDay.fromDateTime(t.finishedAt!.toLocal()).format(context)),
                      ),
                  ]),
                ),
    );
  }
}
