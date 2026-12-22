# Stages and gates

Status — **Approved**

Current stage — **Design and proof**

## Decisions

| ID | Topic | Decision | Rationale | Basis |
|---|---|---|---|---|
| 1 | Stages | Progress through concept, design and proof, construction, release and maintenance. | Each stage answers a different question. | Delegated |
| 2 | Gate decision | Let the project owner proceed, request missing work or revise the design. | Evidence should be able to change the plan. | Delegated |
| 3 | Prototype gate | Stop after the prototype and review the technical assumptions before product code begins. | A wrong foundation costs least to change at this point. | Delegated |
| 4 | Reports | Write one permanent report for every gate. | Later decisions need the original evidence. | Delegated |

## Exit conditions

| Stage | Conditions |
|---|---|
| Concept | Product, interface, technical and production documents exist. The owner has seen the open risks. |
| Design and proof | Prototype questions have measured answers. The walking skeleton and vertical slice work. Technical documents are approved. |
| Construction | The [stable scope](../product/kapsam.md) works. No blocking defect remains. Performance targets are met or explicitly revised. |
| Release | Signed packages install, update and uninstall on supported systems. User and contributor guides are available. |
| Maintenance | Continues while the product is supported. |
