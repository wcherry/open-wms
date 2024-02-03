import 'package:flutter/material.dart';
import 'package:mobile/components/scanner.dart';
import 'package:mobile/login_notification.dart';
import 'package:mobile/model.dart';
import 'package:mobile/screens/landing_screen.dart';
import 'package:mobile/screens/login_screen.dart';
import 'package:mobile/screens/quick_scan.dart';
import 'package:mobile/screens/settings_screen.dart';
import 'package:mobile/service.dart';
import 'package:mobile/settings_notification.dart';

void main() {
  runApp(const OpenWmsApp());
}

class OpenWmsApp extends StatefulWidget {
  const OpenWmsApp({super.key});

  @override
  State<OpenWmsApp> createState() => _OpenWmsState();
}

class _OpenWmsState extends State<OpenWmsApp> {
  final Service service = Service();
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
          setState(() {
            service.hostName = n.hostname;
          });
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
          "/settings": (context) => const SettingsPanel(),
          "/start": (context) => LandingScreen(service: service),
          "/barCodeScanner": (context) => const QuickScanPanel(),
        },
      ),
    );
  }
}
