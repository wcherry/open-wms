import 'package:material_ui/material_ui.dart';
import 'package:mobile_scanner/mobile_scanner.dart';

class ScannerModal extends AlertDialog {
    final MobileScannerController scanner = MobileScannerController(
          detectionSpeed: DetectionSpeed.normal,
          facing: CameraFacing.back,
          torchEnabled: true,
          //autoStart: false,
        );
    final Function qrCodeDetected;

  ScannerModal({super.key, required this.qrCodeDetected});
  
  @override
  Widget build(BuildContext context) {
    return Center(
        child: SizedBox(width: 400, height: 400,
            child:
             MobileScanner(
              // fit: BoxFit.contain,
            controller: scanner,
            onDetect: (capture) {
              // The camera reports a code several times a second: take the first, close once.
              final value = capture.barcodes.isEmpty ? null : capture.barcodes.first.rawValue;
              final route = ModalRoute.of(context);
              if (value == null || route == null || !route.isCurrent) return;
              qrCodeDetected(value);
              Navigator.of(context).pop();
            },
          ),

        ),
    );
  }
}
