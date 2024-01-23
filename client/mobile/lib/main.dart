import 'package:flutter/material.dart';
import 'package:mobile/model.dart';
import 'package:mobile/screens/landing_screen.dart';
import 'package:mobile/screens/login_screen.dart';
import 'package:mobile/screens/settings_screen.dart';
import 'package:mobile/service.dart';
import 'package:mobile/settings_notification.dart';

void main() {
  runApp(const OpenWmsApp());
}

class OpenWmsApp extends StatefulWidget {
  const OpenWmsApp({super.key});

  @override
  State<StatefulWidget> createState() {
    return OpenWmsState();  }
}

class OpenWmsState extends State<OpenWmsApp> {
  Service service = Service();
  User? user;
  String? token;

  @override
  Widget build(BuildContext context) {
    return NotificationListener<SettingsNotification>(
      onNotification: (SettingsNotification n) {
        debugPrint('Notification Received: ${n.hostname}');
        setState(() {
          service.hostName = n.hostname;
        });
        return true;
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
          "/start": (context) => const LandingScreen(),
        },
      ),
    );
  }
}
