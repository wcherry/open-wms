import 'package:material_ui/material_ui.dart';
import 'package:mobile/device_settings.dart';
import 'package:mobile/login_notification.dart';
import 'package:mobile/model.dart';
import 'package:mobile/screens/yard_moves_screen.dart';
import 'package:mobile/screens/landing_screen.dart';
import 'package:mobile/screens/login_screen.dart';
import 'package:mobile/screens/quick_scan.dart';
import 'package:mobile/screens/receive_screen.dart';
import 'package:mobile/screens/report_issue_screen.dart';
import 'package:mobile/screens/adjust_screen.dart';
import 'package:mobile/screens/inspect_screen.dart';
import 'package:mobile/screens/settings_screen.dart';
import 'package:mobile/screens/next_task_screen.dart';
import 'package:mobile/screens/my_day_screen.dart';
import 'package:mobile/screens/move_screen.dart';
import 'package:mobile/screens/build_pallet_screen.dart';
import 'package:mobile/screens/kit_build_screen.dart';
import 'package:mobile/screens/return_receive_screen.dart';
import 'package:mobile/screens/return_disposition_screen.dart';
import 'package:mobile/service.dart';
import 'package:mobile/offline_queue.dart';
import 'package:mobile/token_store.dart';
import 'package:mobile/settings_notification.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final settings = await DeviceSettings.load();
  final service = Service(settings, tokens: SecureTokenStore(), queue: await OfflineQueue.load());
  // A saved login the server still accepts skips the badge scan (design.md §15.8).
  final loggedIn = await service.restoreLogin();
  runApp(OpenWmsApp(settings: settings, service: service, loggedIn: loggedIn));
}

class OpenWmsApp extends StatefulWidget {
  const OpenWmsApp({super.key, required this.settings, this.service, this.loggedIn = false});

  final DeviceSettings settings;
  final Service? service;
  final bool loggedIn;

  @override
  State<OpenWmsApp> createState() => _OpenWmsState();
}

class _OpenWmsState extends State<OpenWmsApp> {
  late final Service service = widget.service ?? Service(widget.settings);
  User? user;
  String? token;

  @override
  Widget build(BuildContext context) {
    return NotificationListener(
      onNotification: (n) {
        debugPrint('Notification Received: $n');
        if (n is LoginNotification) {
          setState(() {
            user = n.user;
            token = n.token;
          });
          service.setToken(n.token);
          return true;
        } else if (n is SettingsNotification) {
          service.settings.saveHostName(n.hostname);
          service.settings.saveTenant(n.tenant);
          return true;
        }
        
        return false;
      },
      child: MaterialApp(
        title: 'OpenWMS Mobile',
        theme: ThemeData(
          colorScheme: ColorScheme.fromSeed(seedColor: Colors.blueGrey),
          useMaterial3: true,
        ),
        initialRoute: widget.loggedIn ? "/start" : "/",
        routes: {
          "/": (context) => LoginScreen(title: 'OpenWMS Mobile', service: service),
          "/settings": (context) => SettingsPanel(settings: service.settings),
          "/start": (context) => LandingScreen(service: service),
          "/barCodeScanner": (context) => const QuickScanPanel(),
          "/receive": (context) => ReceiveScreen(service: service, warehouseId: (ModalRoute.of(context)?.settings.arguments as int?) ?? 1),
          "/reportIssue": (context) => ReportIssueScreen(service: service),
          "/adjust": (context) => AdjustScreen(service: service),
          "/inspect": (context) => InspectScreen(service: service),
          "/returnReceive": (context) => ReturnReceiveScreen(service: service, warehouseId: (ModalRoute.of(context)?.settings.arguments as int?) ?? 1),
          "/returnDisposition": (context) => ReturnDispositionScreen(service: service),
          "/move": (context) => MoveScreen(service: service),
          "/buildPallet": (context) => BuildPalletScreen(service: service),
          "/kitBuilds": (context) => KitBuildScreen(service: service, warehouseId: (ModalRoute.of(context)?.settings.arguments as int?) ?? 1),
          "/moveTasks": (context) => MoveTasksScreen(service: service, warehouseId: (ModalRoute.of(context)?.settings.arguments as int?) ?? 1),
          "/myDay": (context) => MyDayScreen(service: service),
          "/yardMoves": (context) => YardMovesScreen(service: service, warehouseId: (ModalRoute.of(context)?.settings.arguments as int?) ?? 1),
          "/nextTask": (context) => NextTaskScreen(service: service, warehouseId: (ModalRoute.of(context)?.settings.arguments as int?) ?? 1),
        },
      ),
    );
  }
}
