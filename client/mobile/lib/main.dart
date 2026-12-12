import 'package:material_ui/material_ui.dart';
import 'package:mobile/device_settings.dart';
import 'package:mobile/login_notification.dart';
import 'package:mobile/model.dart';
import 'package:mobile/screens/landing_screen.dart';
import 'package:mobile/screens/login_screen.dart';
import 'package:mobile/screens/quick_scan.dart';
import 'package:mobile/screens/receive_screen.dart';
import 'package:mobile/screens/report_issue_screen.dart';
import 'package:mobile/screens/settings_screen.dart';
import 'package:mobile/service.dart';
import 'package:mobile/settings_notification.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final settings = await DeviceSettings.load();
  runApp(OpenWmsApp(settings: settings));
}

class OpenWmsApp extends StatefulWidget {
  const OpenWmsApp({super.key, required this.settings});

  final DeviceSettings settings;

  @override
  State<OpenWmsApp> createState() => _OpenWmsState();
}

class _OpenWmsState extends State<OpenWmsApp> {
  late final Service service = Service(widget.settings);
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
          service.token = n.token;
          return true;
        } else if (n is SettingsNotification) {
          service.settings.saveHostName(n.hostname);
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
        initialRoute: "/",
        routes: {
          "/": (context) => LoginScreen(title: 'OpenWMS Mobile', service: service),
          "/settings": (context) => SettingsPanel(settings: service.settings),
          "/start": (context) => LandingScreen(service: service),
          "/barCodeScanner": (context) => const QuickScanPanel(),
          "/receive": (context) => ReceiveScreen(service: service),
          "/reportIssue": (context) => ReportIssueScreen(service: service),
        },
      ),
    );
  }
}
