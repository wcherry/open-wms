import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'package:mobile/components/notifications_card.dart';
import 'package:mobile/api_models.dart' show NotificationFeed;
import 'package:mobile/api_views.dart';
import 'package:mobile/api_models.dart' as api show Notification;

void main() {
  test('A feed is read with its unread count and entries', () {
    final feed = NotificationFeed.fromJson({
      'unread': 1,
      'items': [
        {'id': 3, 'exceptionId': 9, 'warehouseId': 1, 'level': 0, 'code': 6, 'message': 'Too warm', 'readAt': null, 'createdAt': '2026-12-01T10:00:00Z'},
        {'id': 2, 'exceptionId': 8, 'warehouseId': 1, 'level': 1, 'code': 5, 'message': 'Low', 'readAt': '2026-12-01T11:00:00Z'},
      ],
    });
    expect(feed.unread, 1);
    expect(feed.items.first.isError, isTrue);
    expect(feed.items.first.isRead, isFalse);
    expect(feed.items.last.isRead, isTrue);
  });

  testWidgets('Unread notifications are listed and can be marked read', (tester) async {
    var items = [
      const api.Notification(id: 3, exceptionId: 9, warehouseId: 1, level: 0, code: 6, message: 'Lot 9 is too warm'),
      api.Notification(id: 2, exceptionId: 8, warehouseId: 1, level: 1, code: 5, message: 'Old one', readAt: DateTime(2026)),
    ];
    final marked = <int>[];
    Future<NotificationFeed> load() async => NotificationFeed(unread: items.where((n) => !n.isRead).length, items: items);
    Future<void> markRead(int id) async {
      marked.add(id);
      items = items.where((n) => n.id != id).toList();
    }

    await tester.pumpWidget(MaterialApp(home: Scaffold(body: NotificationsCard(load: load, markRead: markRead))));
    await tester.pump();
    expect(find.text('Lot 9 is too warm'), findsOneWidget);
    expect(find.text('Old one'), findsNothing, reason: 'read entries are not listed');
    expect(find.text('1 new'), findsOneWidget);

    await tester.tap(find.byTooltip('Mark read'));
    await tester.pump();
    await tester.pump();
    expect(marked, [3]);
    expect(find.text('Nothing new.'), findsOneWidget);
    await tester.pumpWidget(const SizedBox());
  });
}
