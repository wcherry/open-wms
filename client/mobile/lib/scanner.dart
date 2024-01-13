import 'dart:typed_data';

import 'package:flutter/material.dart';
import 'package:mobile_scanner/mobile_scanner.dart';

class ScannerModal extends AlertDialog {
    final MobileScannerController scanner = MobileScannerController(
          detectionSpeed: DetectionSpeed.normal,
          facing: CameraFacing.front,
          torchEnabled: true,
          //autoStart: false,
        );

  ScannerModal({super.key});
  
  @override
  Widget build(BuildContext context) {
    return Center(
        child: SizedBox(width: 400, height: 400,
            child:
             MobileScanner(
              // fit: BoxFit.contain,
            controller: scanner,
            onDetect: (capture) {
              final List<Barcode> barcodes = capture.barcodes;
              final Uint8List? image = capture.image;
              for (final barcode in barcodes) {
                debugPrint('Barcode found! ${barcode.rawValue}');
              }
              Navigator.of(context).pop();
            
            },
          ),

        ),
    );
  }
}
