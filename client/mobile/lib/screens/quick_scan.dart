import 'package:flutter/material.dart';
import '../components/scanner.dart';

class QuickScanPanel extends StatefulWidget {
  const QuickScanPanel({super.key});

  @override
  QuickScanPanelState createState() => QuickScanPanelState();
}

class QuickScanPanelState extends State<QuickScanPanel> {
  String barCode = '';

  handleChange() {
    debugPrint('Scanned: $barCode');
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: const Text('Bar Code Scan'),
      ),
      body: Padding(
        padding: const EdgeInsets.all(16.0),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
                    FilledButton(onPressed: () => _dialogBuilder(context), child: const Text('Scan Bar Code')),
            Text('Scanned: $barCode'),

          ],
        ),
      ),
    );
  }
    saveQrCode(String qrCode) {
    setState(() {
      barCode = qrCode;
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
