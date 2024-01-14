import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:mobile/scanner.dart';
import 'package:mobile/service.dart';

void main() {
  runApp(const MyApp());
}

class MyApp extends StatelessWidget {
  const MyApp({super.key});

  // This widget is the root of your application.
  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'OpenWMS Mobile',
      theme: ThemeData(
        colorScheme: ColorScheme.fromSeed(seedColor: Colors.deepPurple),
        useMaterial3: true,
      ),
      home: const MyHomePage(title: 'OpenWMS Mobile'),
    );
  }
}

class MyHomePage extends StatefulWidget {
  const MyHomePage({super.key, required this.title});
  final String title;

  @override
  State<MyHomePage> createState() => _MyHomePageState();
}

class _MyHomePageState extends State<MyHomePage> {
  bool _scannerVisible = false;

  void onPressed() {
    debugPrint('Button Pressed');
    setState(() {
      _scannerVisible = !_scannerVisible;
    });

    loginByPinA();

  }

  
  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: Text(widget.title),
      
      ),
      body: Container(decoration: const BoxDecoration(
          image: DecorationImage(
            image: AssetImage("assets/images/landing_background.jpg"),
            fit: BoxFit.fitHeight,
          ),
      ),
      child: Center(
        child: Card(
          margin: const EdgeInsets.all(64),
          color: Colors.white,
          child: Padding(padding: const EdgeInsets.all(32),
        child: SizedBox(width: 1000, child: Column(children: [
          const Text(
          'Scan Badge to Begin',
          style: TextStyle(
            fontSize: 32,
            fontWeight: FontWeight.bold,
            color: Colors.black,
          ),
        ),
        FilledButton(onPressed: () => _dialogBuilder(context), child: const Text('Scan Badge')),
        const Text(
          'Enter PIN',
          style: TextStyle(
            fontSize: 32,
            fontWeight: FontWeight.bold,
            color: Colors.black,
          ),
        ),
            TextField(
              style: const TextStyle(
            fontSize: 32,
            fontWeight: FontWeight.bold,
            color: Colors.black,
          ),
          maxLength: 4,
              keyboardType: TextInputType.number,
              inputFormatters: <TextInputFormatter>[
                FilteringTextInputFormatter.digitsOnly
              ],
              decoration: const InputDecoration(
                hintText: 'Enter PIN',
                counterText: '',
              ),
            ),
            FilledButton(onPressed: onPressed, child: const Text('Submit')),

      ]),
      ),),),),),
    );
  }

  Future<void> _dialogBuilder(BuildContext context) {
    return showDialog<void>(
      context: context,
      builder: (BuildContext context) {
        return ScannerModal();
      },
    );
  }
}
