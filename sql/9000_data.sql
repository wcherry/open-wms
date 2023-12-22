--
-- This file contains the example data that should be used only for 
-- development and testing. This file should not be used in a PRODUCTION
-- enviornment 
--
INSERT INTO auth_users (name, email_address, password) VALUES
  ('admin', 'admin@dev.null', '$argon2id$v=19$m=19456,t=2,p=1$Bg7Of0oEBrTHsOsivVWl3w$xi2Dg/B/4VBNrDModmxG4avdeKsg4RBN+st6sKbn0r4');

INSERT INTO warehouses (id, name) VALUES 
  (1,'Fresno'), 
  (2,'Bakersfield'), 
  (3,'San Jose');

INSERT INTO exceptions (status, warehouse_id, message) VALUES
  ('NEW', 1, 'Load [123-4567] has no aviable dock to deliver to on 2023-01-12 14:45'),
  ('NEW', 1, 'Item requires temperature range [0°F-30°F] but no avilable locations...'),
  ('NEW', 2, 'Load [123-4567] has no aviable dock to deliver to'),
  ('NEW', 2, 'Load [123-4567] has no aviable dock to deliver to'),
  ('NEW', 3, 'Warehouse transfer of load [123-4567] from [San Jose] to [Fresno] requires...');
  
INSERT INTO loads (type, status, warehouse_id, customer_address_id, dock, reference_number, expected_delivery) VALUES
  ('SHIPPING' , 'TRANSIT', 1, 0, '1', 'BIGLOAD#1', '2023-12-25 12:00:00'),
  ('SHIPPING' , 'TRANSIT', 1, 0, '2', 'BIGLOAD#2', '2023-12-25 12:00:00'),
  ('SHIPPING' , 'LOADING', 1, 0, '3', 'BIGLOAD#3', '2023-12-25 12:00:00'),
  ('SHIPPING' , 'TRANSIT', 1, 0, '4', 'BIGLOAD#4', '2023-12-25 12:00:00'),
  ('RECEIVING', 'TRANSIT', 1, 0, '1', 'OUT GOING#1', '2023-12-25 12:00:00'),
  ('RECEIVING' , 'TRANSIT', 1, 0, '2', 'OUT GOING#1', '2023-12-25 12:00:00'),
  ('RECEIVING' , 'UNLOADING', 1, 0, '3', 'OUT GOING#1', '2023-12-25 12:00:00'),
  ('RECEIVING' , 'DOCK', 1, 0, '4', 'OUT GOING#1', '2023-12-25 12:00:00');

INSERT INTO pallets (id, scan_code) VALUES
  (1,'123123-132123'),(2,'123123-132124'),(3,'123123-132125'),(4,'123123-132126');

INSERT INTO load_pallets (load_id, pallet_id) VALUES
  (1,1), (2,2), (3,3), (4,4);