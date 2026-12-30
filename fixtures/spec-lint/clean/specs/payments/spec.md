# Payments capability spec

## Requirements

### REQ-PAY-001 Card charge
When the customer pays, the system shall charge the card.

Scenario: Charge a card
  Given a valid card
  When the customer pays
  Then the card is charged
