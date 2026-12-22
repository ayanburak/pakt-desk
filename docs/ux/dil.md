# Language and localization

Status — **Approved**

## Principles

[Product identity decisions 11 to 13](../product/kimlik.md) define the interface, diagnostic and documentation languages. This document covers how the application applies them.

## Decisions

| ID | Topic | Decision | Rationale | Basis |
|---|---|---|---|---|
| 1 | Selection | Follow the operating system language when supported and otherwise start in English, with a manual setting. | Users can begin in a familiar language without setup. | Delegated |
| 2 | Interface text | Keep interface text in translation files outside the code. | Contributors can translate without changing program logic. | Delegated |
| 3 | Missing text | Fall back to English and fail automated checks when a supported translation is incomplete. | Users should not see internal text keys. | Delegated |
| 4 | Formats | Follow the user's regional settings for dates, times, numbers and sorting. | Language and region can differ. | Delegated |
| 5 | Turkish text | Apply Turkish case rules to Turkish interface text and accept both dotted and dotless forms in search. | Default case conversion confuses `İ`, `i`, `I` and `ı`. | Delegated |
| 6 | User content | Never translate files, messages or agent output automatically. | Translation can change meaning and consume quota. | Delegated |
| 7 | Error display | Show a translated explanation with the original English diagnostic available on demand. | Users need clarity and contributors need the exact message. | Delegated |
| 8 | Layout | Test every screen with both languages. | Translated labels differ in length. | Delegated |
