import 'package:material_ui/material_ui.dart';
import 'package:mobile/model.dart';
import 'package:mobile/service.dart';
import 'package:intl/intl.dart';
import 'package:mobile/components/notifications_card.dart';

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

  WorkerInfo? workerInfo;
  List<Shift> shifts = [];
  bool clockIn = true; 
  
  @override
  void initState() {
    super.initState();
    service = widget.service;
    //your code here
    getWorkerInfo();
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
            Wrap(spacing: 12, children: [
              FilledButton.icon(
                onPressed: () => Navigator.of(context).pushNamed('/receive'),
                icon: const Icon(Icons.move_to_inbox),
                label: const Text('Receive'),
              ),
              OutlinedButton.icon(
                onPressed: () => Navigator.of(context).pushNamed('/reportIssue'),
                icon: const Icon(Icons.build),
                label: const Text('Report issue'),
              ),
            ]),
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
