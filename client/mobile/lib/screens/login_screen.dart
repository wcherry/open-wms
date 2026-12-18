import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:mobile/app_version.dart';
import 'package:mobile/components/scanner.dart';
import 'package:mobile/login_notification.dart';
import 'package:mobile/screens/quick_scan.dart';
import 'package:mobile/service.dart';
import 'package:mobile/screens/settings_screen.dart';

class LoginScreen extends StatefulWidget {
  const LoginScreen({super.key, required this.title, required this.service});
  final String title;
  final Service service;

  @override
  State<LoginScreen> createState() => _LoginScreenState();
}

class _LoginScreenState extends State<LoginScreen> {
  bool _scannerVisible = false;
  String qrCode = '';
  String pin = '';
  late Service service;
  /// Set when the server needs a newer app (design.md §21.1)
  String? tooOld;

  ColorScheme selectedColorScheme = const ColorScheme.light();
  
  @override
  void initState() {
    super.initState();
    service = widget.service;
    _checkVersion();
  }

  /// Asks the server for the oldest app build it accepts. Offline, or on an older server
  /// without the endpoint, sign-in goes ahead as before.
  Future<void> _checkVersion() async {
    try {
      final v = await service.getServerVersion();
      if (mounted && appBuild < v.minMobileBuild) {
        setState(() => tooOld = 'This app (build $appBuild) is too old for the server (${v.version}), which needs build ${v.minMobileBuild} or newer. '
            'Update the app to sign in.');
      }
    } catch (_) {}
  }

  void onPressed() {
    debugPrint('Button Pressed');
    setState(() {
      _scannerVisible = !_scannerVisible;
    });

    service.loginByPinA(qrCode, pin).then((value) {
      debugPrint('Authenticated User: ${value.user.username}');
      if (!mounted) return;
      LoginNotification(value.user, value.token).dispatch(context);
      Navigator.pushReplacementNamed(context, '/start');
    });
  }
  
  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: Text(widget.title),
      
      ),
      drawer: Drawer(
        child: ListView(
          padding: EdgeInsets.zero,
          children: <Widget>[
            const DrawerHeader(
              decoration: BoxDecoration(
                // color: Colors.deepPurple,
              ),
              child: Text('OpenWMS Mobile'),
            ),
            ListTile(
              title: const Text('Home'),
              onTap: () {
                Navigator.pop(context);
              },
            ),
            ListTile(
              title: const Text('Settings'),
              onTap: () {
                // display the settings panel
                Navigator.push(
                  context,
                  MaterialPageRoute(builder: (context) => SettingsPanel(settings: service.settings)),
                );
                // Navigator.pop(context);
                }
              
            ),
            ListTile(
              title: const Text('Quick Scan'),
              onTap: () {
                // display the settings panel
                Navigator.push(
                  context,
                  MaterialPageRoute(builder: (context) => const QuickScanPanel()),
                );
                // Navigator.pop(context);
                }
              
            ),
            ListTile(
              title: const Text('About'),
              onTap: () {
                Navigator.pop(context);
              },
            ),
          ],
        ),
      ),
      body: Center(
        child: Card(
          color: Colors.white,
          child: Padding(padding: const EdgeInsets.all(32),
        child: SizedBox(width: 1000, child: Column(children: [
          if (tooOld != null)
            Padding(
              padding: const EdgeInsets.only(bottom: 16),
              child: Text(tooOld!, key: const Key('updateApp'), style: const TextStyle(color: Colors.red, fontSize: 18)),
            ),
          const Text(
          'Scan Badge',
          style: TextStyle(
            fontSize: 32,
            fontWeight: FontWeight.bold,
            color: Colors.black,
          ),
        ),
        const SizedBox(height: 16),
        FilledButton(onPressed: () => _dialogBuilder(context), child: const Text('Scan Badge')),
        const SizedBox(height: 32),
        const Text(
          'Enter PIN',
          style: TextStyle(
            fontSize: 32,
            fontWeight: FontWeight.bold,
            color: Colors.black,
          ),
        ),
        SizedBox(
          width: 180.0,
          child: 
            TextField(              
          style: const TextStyle(
            fontSize: 32,
            fontWeight: FontWeight.bold,
            color: Colors.black,
          ),
          maxLength: 4,
          textAlign: TextAlign.center,
          keyboardType: TextInputType.number,
          onChanged: savePin,
          inputFormatters: <TextInputFormatter>[
            FilteringTextInputFormatter.digitsOnly
          ],
          decoration: const InputDecoration(
            hintText: 'Enter PIN',
            counterText: '',
          ),
        ),),
        const SizedBox(height: 16),
        FilledButton(onPressed: tooOld == null && qrCode.length> 12 && pin.length ==4 ? onPressed : null, child: const Text('Submit')),
      ]),
      ),),),),
    );
  }

  void saveQrCode(String qrCode) {
    setState(() {
      this.qrCode = qrCode;
    });
  }

  void savePin(String pin) {
    setState(() {
      this.pin = pin;
    });
  }

  Future<void> _dialogBuilder(BuildContext context) {
    return showDialog<void>(
      context: context,
      builder: (BuildContext context) {
        return ScannerModal(qrCodeDetected: saveQrCode);
      },
    );
  }
}