import 'dart:typed_data';

import 'package:image_picker/image_picker.dart';
import 'package:material_ui/material_ui.dart';

import '../service.dart';

const issueTypes = ['EQUIPMENT', 'FACILITY', 'DOCK', 'SAFETY', 'OTHER'];
const priorities = ['LOW', 'MEDIUM', 'HIGH', 'CRITICAL'];

/// The content type of a photo, from its file name; JPEG when unsure.
String photoContentType(String name) {
  final lower = name.toLowerCase();
  if (lower.endsWith('.png')) return 'image/png';
  if (lower.endsWith('.webp')) return 'image/webp';
  return 'image/jpeg';
}

/// Reports a maintenance issue in the worker's warehouse, with an optional photo.
class ReportIssueScreen extends StatefulWidget {
  const ReportIssueScreen({super.key, required this.service, this.picker});

  final Service service;
  final ImagePicker? picker;

  @override
  State<ReportIssueScreen> createState() => _ReportIssueScreenState();
}

class _ReportIssueScreenState extends State<ReportIssueScreen> {
  final description = TextEditingController();
  String issueType = issueTypes.first;
  String priority = 'MEDIUM';
  Uint8List? photo;
  String photoType = 'image/jpeg';
  String? error;
  bool busy = false;

  @override
  void dispose() {
    description.dispose();
    super.dispose();
  }

  Future<void> _takePhoto(ImageSource source) async {
    final picked = await (widget.picker ?? ImagePicker()).pickImage(source: source, maxWidth: 1600, imageQuality: 80);
    if (picked == null) return;
    final bytes = await picked.readAsBytes();
    setState(() {
      photo = bytes;
      photoType = picked.mimeType ?? photoContentType(picked.name);
    });
  }

  Future<void> _submit() async {
    setState(() {
      busy = true;
      error = null;
    });
    try {
      final worker = await widget.service.getMobileWorkerInfo();
      final warehouseId = worker.defaultWarehouseId;
      if (warehouseId == null) throw Exception('Your worker record has no warehouse');
      final id = await widget.service.createMaintenanceIssue(
          warehouseId: warehouseId, issueType: issueType, priority: priority, description: description.text.trim());
      if (photo != null) await widget.service.uploadPhoto(id, photo!, photoType);
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text('Reported issue $id')));
      Navigator.of(context).pop();
    } catch (e) {
      setState(() => error = e.toString());
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Report issue')),
      body: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          DropdownButtonFormField<String>(
            initialValue: issueType,
            decoration: const InputDecoration(labelText: 'Type', border: OutlineInputBorder()),
            items: [for (final t in issueTypes) DropdownMenuItem(value: t, child: Text(t))],
            onChanged: (v) => setState(() => issueType = v ?? issueType),
          ),
          const SizedBox(height: 12),
          DropdownButtonFormField<String>(
            initialValue: priority,
            decoration: const InputDecoration(labelText: 'Priority', border: OutlineInputBorder()),
            items: [for (final p in priorities) DropdownMenuItem(value: p, child: Text(p))],
            onChanged: (v) => setState(() => priority = v ?? priority),
          ),
          const SizedBox(height: 12),
          TextField(
            controller: description,
            minLines: 3,
            maxLines: 6,
            decoration: const InputDecoration(labelText: "What's wrong?", border: OutlineInputBorder()),
            onChanged: (_) => setState(() {}),
          ),
          const SizedBox(height: 12),
          Row(children: [
            OutlinedButton.icon(
                onPressed: busy ? null : () => _takePhoto(ImageSource.camera), icon: const Icon(Icons.photo_camera), label: const Text('Take photo')),
            const SizedBox(width: 8),
            TextButton(onPressed: busy ? null : () => _takePhoto(ImageSource.gallery), child: const Text('Choose photo')),
          ]),
          if (photo != null) Padding(padding: const EdgeInsets.only(top: 8), child: Image.memory(photo!, height: 200)),
          if (error != null) Padding(padding: const EdgeInsets.only(top: 8), child: Text(error!, style: const TextStyle(color: Colors.red))),
          const SizedBox(height: 16),
          FilledButton(onPressed: busy || description.text.trim().isEmpty ? null : _submit, child: const Text('Report')),
        ],
      ),
    );
  }
}
