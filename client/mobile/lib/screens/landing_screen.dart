import 'package:material_ui/material_ui.dart';
import 'package:mobile/api_models.dart' show MobileWorker, MobileShift;
import 'package:mobile/service.dart';
import 'package:intl/intl.dart';
import 'package:mobile/components/notifications_card.dart';
import 'package:mobile/screens/my_day_screen.dart';

class LandingScreen extends StatefulWidget {
  final Service service;

  const LandingScreen({super.key, required this.service});

  @override
  State<LandingScreen> createState() => _LandingScreenState();
}

class _LandingScreenState extends State<LandingScreen> {
  final DateFormat dateFormatter = DateFormat('yyyy-MM-dd');
  final DateFormat timeFormatter = DateFormat('hh:mm a');

  late Service service;

  MobileWorker? workerInfo;
  List<MobileShift> shifts = [];
  bool clockIn = true; 
  
  @override
  void initState() {
    super.initState();
    service = widget.service;
    getWorkerInfo();
    // Send anything queued while offline.
    if (!service.queue.isEmpty) service.flushQueue().then((_) { if (mounted) setState(() {}); });
  }

  void handleClockInOut() {
    service.clockInClockOut(clockIn ? "IN" : "OUT").then((value) {
      setState(() {
        workerInfo = value;
        clockIn = !clockIn;
      });
    });
  }

  void getWorkerInfo(){
    service.getMobileWorkerInfo().then((value) {
      debugPrint('Worker Info: $value');
      setState(() {
        workerInfo = value;
      });
    });

    service.getMobileWorkerShifts().then((value) {
      debugPrint('Shifts: $value');
      setState(() {
        shifts = value;
      });
    });
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: const Text('Landing Page'),
        actions: [
          IconButton(
            key: const Key('logout'),
            icon: const Icon(Icons.logout),
            tooltip: 'Log out',
            onPressed: () async {
              final navigator = Navigator.of(context);
              await service.logout();
              navigator.pushNamedAndRemoveUntil('/', (_) => false);
            },
          ),
        ],
      ),
      body: Padding(padding: const EdgeInsets.fromLTRB(40,0,20, 10),
        child: Column(
          mainAxisAlignment: MainAxisAlignment.center,
          children: <Widget>[
            Text('Welcome ${workerInfo?.firstName} ${workerInfo?.lastName}'),
            Text("Your shift starts in ${DateTime.now().hour} minutes"),
            ElevatedButton(onPressed: handleClockInOut,
              child: Text(clockIn ? "Clock In" : "Clock Out"),
            ),
            const SizedBox(height: 20,),
            Wrap(spacing: 12, runSpacing: 8, children: [
              FilledButton.icon(
                key: const Key('nextTask'),
                onPressed: () => Navigator.of(context).pushNamed('/nextTask', arguments: workerInfo?.defaultWarehouseId ?? 1),
                icon: const Icon(Icons.playlist_play),
                label: const Text('Get next task'),
              ),
              OutlinedButton.icon(
                key: const Key('myDay'),
                onPressed: () => Navigator.of(context).pushNamed('/myDay'),
                icon: const Icon(Icons.insights),
                label: const Text('My day'),
              ),
              OutlinedButton.icon(
                key: const Key('indirectWork'),
                onPressed: () => chooseIndirectWork(context, service),
                icon: const Icon(Icons.timer),
                label: const Text('Indirect work'),
              ),
              FilledButton.icon(
                onPressed: () => Navigator.of(context).pushNamed('/receive', arguments: workerInfo?.defaultWarehouseId ?? 1),
                icon: const Icon(Icons.move_to_inbox),
                label: const Text('Receive'),
              ),
              OutlinedButton.icon(
                onPressed: () => Navigator.of(context).pushNamed('/inspect'),
                icon: const Icon(Icons.fact_check),
                label: const Text('QC inspect'),
              ),
              OutlinedButton.icon(
                key: const Key('returnReceive'),
                onPressed: () => Navigator.of(context).pushNamed('/returnReceive', arguments: workerInfo?.defaultWarehouseId ?? 1),
                icon: const Icon(Icons.assignment_return),
                label: const Text('Receive a return'),
              ),
              OutlinedButton.icon(
                key: const Key('returnDisposition'),
                onPressed: () => Navigator.of(context).pushNamed('/returnDisposition'),
                icon: const Icon(Icons.rule),
                label: const Text('Decide a return'),
              ),
              OutlinedButton.icon(
                onPressed: () => Navigator.of(context).pushNamed('/adjust'),
                icon: const Icon(Icons.exposure),
                label: const Text('Adjust stock'),
              ),
              OutlinedButton.icon(
                key: const Key('putBack'),
                onPressed: () => Navigator.of(context).pushNamed('/putBack'),
                icon: const Icon(Icons.undo),
                label: const Text('Put back picked'),
              ),
              OutlinedButton.icon(
                onPressed: () => Navigator.of(context).pushNamed('/move'),
                icon: const Icon(Icons.open_with),
                label: const Text('Move stock'),
              ),
              OutlinedButton.icon(
                onPressed: () => Navigator.of(context).pushNamed('/kitBuilds', arguments: workerInfo?.defaultWarehouseId ?? 1),
                icon: const Icon(Icons.handyman),
                label: const Text('Kit builds'),
              ),
              OutlinedButton.icon(
                onPressed: () => Navigator.of(context).pushNamed('/buildPallet'),
                icon: const Icon(Icons.view_in_ar),
                label: const Text('Build pallet'),
              ),
              OutlinedButton.icon(
                onPressed: () => Navigator.of(context).pushNamed('/moveTasks', arguments: workerInfo?.defaultWarehouseId ?? 1),
                icon: const Icon(Icons.swap_horiz),
                label: const Text('Move tasks'),
              ),
              OutlinedButton.icon(
                key: const Key('yardMoves'),
                onPressed: () => Navigator.of(context).pushNamed('/yardMoves', arguments: workerInfo?.defaultWarehouseId ?? 1),
                icon: const Icon(Icons.local_shipping),
                label: const Text('Yard moves'),
              ),
              OutlinedButton.icon(
                onPressed: () => Navigator.of(context).pushNamed('/reportIssue'),
                icon: const Icon(Icons.build),
                label: const Text('Report issue'),
              ),
            ]),
            if (!service.queue.isEmpty || service.queue.failures.isNotEmpty) ...[
              const SizedBox(height: 12),
              OfflineCard(service: service, onChanged: () => setState(() {})),
            ],
            const SizedBox(height: 20,),
            NotificationsCard(load: service.getNotifications, markRead: service.markNotificationRead),
            const SizedBox(height: 20,),
            Table(
          defaultColumnWidth: const FlexColumnWidth(1.0),
          children: shifts
              .asMap()
              .entries
              .map((shiftEntry) {
            // final index = shiftEntry.key;
            final shift = shiftEntry.value;
            return TableRow(
              children: [
                TableCell(
                  child: 
                      Text(
                        dateFormatter.format(shift.startTime),
                        style: const TextStyle(
                          fontSize: 16.0,
                          // decoration: task.isCompleted
                          //     ? TextDecoration.lineThrough
                          //     : TextDecoration.none,
                        ),
                      ),),
                TableCell(
                  child: 
                      Text(
                        timeFormatter.format(shift.startTime),
                        style: const TextStyle(
                          fontSize: 16.0,
                          // decoration: task.isCompleted
                          //     ? TextDecoration.lineThrough
                          //     : TextDecoration.none,
                        ),
                      ),),
                  TableCell(
                    child: 
                      Text(
                         timeFormatter.format(shift.endTime),
                        style: const TextStyle(
                          fontSize: 16.0,
                          // decoration: task.isCompleted
                          //     ? TextDecoration.lineThrough
                          //     : TextDecoration.none,
                        ),
                      ),
                      )
                    ],
            );
          })
              .toList(),
        ),




          ],
        ),
        
      ),
    );
  }
}

/// Changes saved while offline, with a button to send them now.
class OfflineCard extends StatelessWidget {
  const OfflineCard({super.key, required this.service, required this.onChanged});

  final Service service;
  final VoidCallback onChanged;

  @override
  Widget build(BuildContext context) {
    final failures = service.queue.failures;
    return Card(
      child: ListTile(
        leading: const Icon(Icons.cloud_off),
        title: Text('${service.queue.length} changes waiting for the network'),
        subtitle: failures.isEmpty ? null : Text('Refused by the server:\n${failures.join('\n')}'),
        trailing: TextButton(
          onPressed: () async {
            final messenger = ScaffoldMessenger.of(context);
            final sent = await service.flushQueue();
            messenger.showSnackBar(SnackBar(content: Text('Sent $sent; ${service.queue.length} still waiting')));
            onChanged();
          },
          child: const Text('Sync now'),
        ),
      ),
    );
  }
}
