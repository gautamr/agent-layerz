# Orders capability spec

## Requirements

### REQ-ORD-001 Order total
When the customer pays, the system shall send a receipt.
- Stories: S-1.

Scenario: Pay an order           (REQ-ORD-001)
  Given an open order
  When the customer pays
  Then a receipt is sent
