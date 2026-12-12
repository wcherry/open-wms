import 'package:material_ui/material_ui.dart';

import 'scanner.dart';

/// A text field for a bar code: type it, or tap the camera to scan it. Calls [onSubmitted]
/// with the code either way.
class ScanField extends StatefulWidget {
  const ScanField({super.key, required this.label, required this.onSubmitted, this.enabled = true});

  final String label;
  final ValueChanged<String> onSubmitted;
  final bool enabled;

  @override
  State<ScanField> createState() => _ScanFieldState();
}

class _ScanFieldState extends State<ScanField> {
  final controller = TextEditingController();

  @override
  void dispose() {
    controller.dispose();
    super.dispose();
  }

  void _submit(String code) {
    final trimmed = code.trim();
    if (trimmed.isEmpty) return;
    controller.text = trimmed;
    widget.onSubmitted(trimmed);
  }

  Future<void> _scan() {
    return showDialog<void>(
      context: context,
      builder: (context) => ScannerModal(qrCodeDetected: (String? code) => _submit(code ?? '')),
    );
  }

  @override
  Widget build(BuildContext context) {
    return TextField(
      controller: controller,
      enabled: widget.enabled,
      textInputAction: TextInputAction.go,
      onSubmitted: _submit,
      decoration: InputDecoration(
        labelText: widget.label,
        border: const OutlineInputBorder(),
        suffixIcon: IconButton(
          tooltip: 'Scan with the camera',
          icon: const Icon(Icons.qr_code_scanner),
          onPressed: widget.enabled ? _scan : null,
        ),
      ),
    );
  }
}
