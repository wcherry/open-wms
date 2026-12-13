-- Group A step A7: freight documents (agent_docs/design.md §17.7).

-- Freight description of an item, for the bill of lading. All optional.
ALTER TABLE items ADD COLUMN freight_class TEXT;          -- NMFC class: 50 to 500, e.g. '70' or '77.5'
ALTER TABLE items ADD COLUMN nmfc_code TEXT;              -- NMFC item number, e.g. '79300-07'
ALTER TABLE items ADD COLUMN hazmat BOOLEAN NOT NULL DEFAULT false;
ALTER TABLE items ADD COLUMN hazmat_description TEXT;     -- e.g. 'UN1993, Flammable liquid, n.o.s., 3, PG III'

-- What the carrier should know on delivery, printed on the bill of lading.
ALTER TABLE orders ADD COLUMN delivery_instructions TEXT;
