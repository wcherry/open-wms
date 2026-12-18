import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:mobile/device_settings.dart';
import 'package:mobile/offline_queue.dart';
import 'package:mobile/screens/my_day_screen.dart';
import 'package:mobile/service.dart';

http.Response json(Object body, [int status = 200]) =>
    http.Response(jsonEncode(body), status, headers: {'content-type': 'application/json'});

Map<String, dynamic> today({int tasks = 7, double? performance = 112.5}) => {
      'key': '2', 'label': 'Jack Black', 'tasks': tasks, 'units': 48, 'lines': 9, 'shorts': 1, 'refusedScans': 0, 'timedTasks': tasks,
      'earnedSeconds': 900.0, 'directSeconds': 800, 'clockedSeconds': 7200, 'indirectSeconds': 1800, 'unaccountedSeconds': 4600,
      'performance': performance, 'utilization': 11.1, 'unitsPerHour': 24.0, 'linesPerHour': 4.5, 'tasksPerHour': 3.5,
    };

const meeting = {'id': 5, 'userId': 2, 'warehouseId': 1, 'activity': 'MEETING', 'startedAt': '2026-12-17T09:00:00Z'};

Map<String, dynamic> myDay({Object? activity}) => {
      'clockedInAt': '2026-12-17T08:00:00Z',
      'activity': activity,
      'today': today(),
      'finished': [
        {'id': 40, 'kind': 'MOVE', 'title': 'Move 5 x S-1', 'status': 'DONE', 'finishedAt': '2026-12-17T08:30:00Z', 'units': 5, 'standardSeconds': 90.0, 'actualSeconds': 75},
        {'id': 41, 'kind': 'PICK', 'title': 'Pick 2 x S-2', 'status': 'SHORT', 'finishedAt': '2026-12-17T08:40:00Z', 'units': 1, 'standardSeconds': 40.0},
      ],
    };

void main() {
  testWidgets('My day shows today\'s numbers, the tasks finished, and ends the indirect work', (tester) async {
    var activity = meeting as Object?;
    final sent = <String>[];
    final client = MockClient((request) async {
      sent.add('${request.method} ${request.url.path}');
      if (request.url.path == '/api/labor/me') return json(myDay(activity: activity));
      if (request.url.path == '/api/labor/indirect/5/end') {
        activity = null;
        return json({...meeting, 'endedAt': '2026-12-17T09:30:00Z'});
      }
      return json({});
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: MyDayScreen(service: service)));
    await tester.pumpAndSettle();

    expect(find.text('7'), findsOneWidget);
    expect(find.text('113%'), findsOneWidget);
    expect(find.text('On tasks 13 min · indirect 30 min · clocked 2 h'), findsOneWidget);
    expect(find.text('1 short, 0 scans to redo'), findsOneWidget);
    expect(find.text('Move 5 x S-1'), findsOneWidget);
    expect(find.text('1 min of 2 min'), findsOneWidget);
    expect(find.text('not timed'), findsOneWidget);
    expect(find.text('Meeting'), findsOneWidget);

    await tester.tap(find.byKey(const Key('endActivity')));
    await tester.pumpAndSettle();
    expect(sent, contains('PUT /api/labor/indirect/5/end'));
    expect(find.byKey(const Key('currentActivity')), findsNothing);
    expect(find.byKey(const Key('startIndirect')), findsOneWidget);
  });

  testWidgets('Indirect work is chosen from a list, and saved offline without a network', (tester) async {
    var online = true;
    final bodies = <Object?>[];
    final client = MockClient((request) async {
      if (request.url.path == '/api/labor/me') return json(myDay());
      if (!online) throw const SocketException('no network');
      bodies.add(jsonDecode(request.body));
      return json({...meeting, 'id': 6, 'activity': 'BREAK'}, 201);
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: MyDayScreen(service: service)));
    await tester.pumpAndSettle();

    await tester.tap(find.byKey(const Key('startIndirect')));
    await tester.pumpAndSettle();
    expect(find.text('Waiting for work'), findsOneWidget);
    await tester.tap(find.byKey(const Key('activity-BREAK')));
    await tester.pumpAndSettle();
    expect(bodies, [
      {'activity': 'BREAK'}
    ]);
    expect(find.textContaining('Break started. It ends when you start your next task.'), findsOneWidget);

    online = false;
    await tester.tap(find.byKey(const Key('startIndirect')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('activity-CLEANING')));
    await tester.pumpAndSettle();
    expect(service.queue.items.single.path, '/api/labor/indirect');
    expect(find.textContaining('Cleaning saved offline'), findsOneWidget);
  });

  test('durations read the same as on the web', () {
    expect([duration(40), duration(600), duration(3900), duration(null)], ['40 s', '10 min', '1 h 5 min', '–']);
  });
}
