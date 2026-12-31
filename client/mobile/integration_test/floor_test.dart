// K6: the handheld app against the e2e stack. A worker signs in with their badge, receives a
// pallet and puts it away, then picks an order from the queue, each by typing the scans as a
// wedge scanner would. See stack.dart for how to run it.
import 'package:material_ui/material_ui.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:mobile/device_settings.dart';
import 'package:mobile/main.dart';
import 'package:mobile/service.dart';
import 'package:mobile/token_store.dart';

import 'stack.dart';

/// Types [code] into the scan field [key] (or the one labelled [label]) and submits it.
Future<void> scan(WidgetTester tester, String code, {Key? key, String? label}) async {
  final field = key != null ? find.descendant(of: find.byKey(key), matching: find.byType(TextField)) : find.widgetWithText(TextField, label!);
  await tester.enterText(field.first, code);
  // A wedge scanner ends with Enter, which submits the field. The live binding's test keyboard
  // doesn't reattach after the first submit, so submit the field the way Enter does.
  tester.widget<TextField>(field.first).onSubmitted!(code);
  await settle(tester);
}

/// Lets requests to the stack finish: pumpAndSettle alone doesn't wait for real network time.
Future<void> settle(WidgetTester tester, {Duration step = const Duration(milliseconds: 200), int steps = 15}) async {
  for (var i = 0; i < steps; i++) {
    await tester.runAsync(() => Future<void>.delayed(step));
    await tester.pump();
  }
}

Future<void> until(WidgetTester tester, Finder finder, {int tries = 50}) async {
  for (var i = 0; i < tries && finder.evaluate().isEmpty; i++) {
    await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 200)));
    await tester.pump();
  }
  if (finder.evaluate().isEmpty) {
    // What was on screen instead, to read in the failure.
    final texts = find.byType(Text).evaluate().map((e) => (e.widget as Text).data).whereType<String>().join(' | ');
    fail('Not found: $finder. On screen: $texts');
  }
}

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  late E2eStack stack;
  late Service service;
  late DeviceSettings settings;
  late int fresno;

  setUpAll(() async {
    stack = await E2eStack.signIn();
    fresno = await stack.warehouse('Fresno');
  });

  setUp(() async {
    settings = DeviceSettings.inMemory(hostName: baseUrl, deviceId: demoDevice);
    service = Service(settings, tokens: MemoryTokenStore());
    // Most tests start signed in; 'sign in at the login screen' goes through the screen.
    final auth = await service.loginByPinA(workerBadge, workerPin);
    await service.setToken(auth.token);
  });

  Future<void> start(WidgetTester tester) async {
    await tester.pumpWidget(OpenWmsApp(settings: settings, service: service, loggedIn: true));
    await until(tester, find.byKey(const Key('nextTask')));
  }

  testWidgets('sign in at the login screen by typing the badge (KI-116)', (tester) async {
    final fresh = Service(settings, tokens: MemoryTokenStore());
    await tester.pumpWidget(OpenWmsApp(settings: settings, service: fresh));
    await until(tester, find.byKey(const Key('badgeCode')));
    // The badge as a wedge scanner sends it: the code, then Enter, which moves to the PIN
    await scan(tester, workerBadge, label: 'Badge');
    await scan(tester, workerPin, label: 'Enter PIN');
    await until(tester, find.byKey(const Key('nextTask')));
  });

  testWidgets('receive a pallet and put it away', (tester) async {
    final sku = await stack.item(fresno);
    final shelf = await stack.location(fresno);
    final load = await stack.receivingLoad(fresno, sku, 12);

    await start(tester);
    await tester.tap(find.text('Receive'));
    await settle(tester);
    await scan(tester, load.pallet, key: const ValueKey('pallet-0'));
    await until(tester, find.text('Receive pallet'));
    await tester.tap(find.text('Receive pallet'));
    await settle(tester);

    await until(tester, find.byKey(ValueKey('location-${load.palletId}')));
    await scan(tester, shelf, key: ValueKey('location-${load.palletId}'));
    await tester.runAsync(() async {
      expect(await stack.onHand(sku, fresno), 12);
    });
  });

  testWidgets('pick an order from the queue', (tester) async {
    final sku = await stack.item(fresno);
    final shelf = await stack.location(fresno);
    // Stock on the shelf, received through the API.
    final load = await stack.receivingLoad(fresno, sku, 20);
    await stack.call('PUT', '/api/loads/${load.loadId}/receive/${load.palletId}');
    await stack.call('PUT', '/api/pallets/${load.palletId}/putaway', {'storageScanCode': shelf});
    final order = await stack.releasedPick(fresno, sku, 5);
    // The worker gets only this test's shelf, from the first task on.
    final worker = await stack.userId('jblack');
    await stack.resetWorker(worker, zones: [shelf]);
    addTearDown(() => stack.resetWorker(worker));

    await start(tester);
    await tester.tap(find.byKey(const Key('nextTask')));
    await settle(tester);
    // Only this test's shelf: its zone.
    await tester.tap(find.byKey(const Key('zoneButton')));
    await settle(tester, steps: 3);
    await tester.enterText(find.byKey(const Key('zone')), shelf);
    await tester.tap(find.text('Save'));
    await settle(tester);

    // The queue shows the task; Start opens it.
    await until(tester, find.textContaining('Pick 5'));
    await tester.tap(find.widgetWithText(FilledButton, 'Start'));
    await settle(tester);
    await until(tester, find.byKey(const Key('scanLocation')));
    // A wrong shelf is refused on the spot.
    await scan(tester, 'NOWHERE', key: const Key('scanLocation'));
    expect(find.byKey(const Key('pickError')), findsOneWidget);
    await scan(tester, shelf, key: const Key('scanLocation'));
    await until(tester, find.byKey(const Key('scanItem')));
    await scan(tester, sku, key: const Key('scanItem'));
    await until(tester, find.byKey(const Key('scanPallet')));
    await scan(tester, 'TOTE-${unique('E2E')}', key: const Key('scanPallet'));
    await until(tester, find.byKey(const Key('pickMessage')));
    expect(find.textContaining('Picked 5'), findsOneWidget);
    await tester.runAsync(() async {
      expect(await stack.orderStatus(order), 'PICKED');
    });
  });
}
