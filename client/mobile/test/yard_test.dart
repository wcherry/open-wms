import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:material_ui/material_ui.dart';

import 'package:mobile/device_settings.dart';
import 'package:mobile/offline_queue.dart';
import 'package:mobile/screens/yard_moves_screen.dart';
import 'package:mobile/service.dart';

http.Response json(Object body, [int status = 200]) =>
    http.Response(jsonEncode(body), status, headers: {'content-type': 'application/json'});

const move = {
  'key': 'task-5', 'kind': 'YARD_MOVE', 'taskId': 5, 'status': 'ASSIGNED', 'title': 'Move trailer T7 to dock #2',
  'detail': 'Trailer T7 from Spot S1 to Dock #2', 'location': 'Dock #2', 'scanCode': '#2',
};

void main() {
  testWidgets('A jockey gets a yard move, a wrong scan is refused, the right one confirms it', (tester) async {
    final sent = <String>[];
    var moves = 1;
    final client = MockClient((request) async {
      sent.add('${request.method} ${request.url.path}${request.method == 'PUT' ? ' ${request.body}' : ''}');
      if (request.url.path == '/api/mobile/yard-moves/next') {
        expect(request.url.queryParameters['warehouseId'], '3');
        return moves > 0 ? json(move) : http.Response('', 204);
      }
      if (request.url.path == '/api/yard/moves/5/confirm') {
        final scan = (jsonDecode(request.body) as Map)['scanCode'];
        if (scan != '#2') return json({'status': 'fail', 'code': 'INVALID', 'message': 'Wrong place: scan #2'}, 400);
        moves = 0;
        return json({'id': 5, 'message': 'Trailer T7 is at dock #2'});
      }
      return json({});
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: YardMovesScreen(service: service, warehouseId: 3)));
    await tester.pumpAndSettle();
    expect(find.text('Move trailer T7 to dock #2'), findsOneWidget);
    expect(find.text('Trailer T7 from Spot S1 to Dock #2'), findsOneWidget);

    await tester.enterText(find.byKey(const Key('scanYardDestination')), 'S9');
    await tester.tap(find.byKey(const Key('confirmYardMove')));
    await tester.pumpAndSettle();
    expect(find.textContaining('Wrong place'), findsOneWidget);

    await tester.enterText(find.byKey(const Key('scanYardDestination')), '#2');
    await tester.testTextInput.receiveAction(TextInputAction.go);
    await tester.pumpAndSettle();
    expect(find.text('Trailer T7 is at dock #2'), findsOneWidget);
    expect(find.byKey(const Key('noYardMoves')), findsOneWidget);
    expect(sent.where((s) => s.startsWith('PUT')).toList(), ['PUT /api/yard/moves/5/confirm {"scanCode":"S9"}', 'PUT /api/yard/moves/5/confirm {"scanCode":"#2"}']);
  });

  testWidgets('Skip hands the move back', (tester) async {
    final sent = <String>[];
    final client = MockClient((request) async {
      sent.add('${request.method} ${request.url.path}');
      if (request.url.path == '/api/mobile/yard-moves/next') return sent.length == 1 ? json(move) : http.Response('', 204);
      return json({});
    });
    final service = Service(DeviceSettings.inMemory(), client: client, queue: OfflineQueue.inMemory());
    await tester.pumpWidget(MaterialApp(home: YardMovesScreen(service: service, warehouseId: 1)));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const Key('skipYardMove')));
    await tester.pumpAndSettle();
    expect(sent, contains('PUT /api/tasks/5/skip'));
    expect(find.byKey(const Key('noYardMoves')), findsOneWidget);
  });
}
