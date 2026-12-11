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
              final List<Barcode> barcodes = capture.barcodes;
              // final Uint8List? image = capture.image;
              final barcode =  barcodes[0];
              debugPrint('Barcode found! ${barcode.rawValue}');
              qrCodeDetected(barcode.rawValue);
              Navigator.of(context).pop();
            
            },
          ),

        ),
    );
  }
}
