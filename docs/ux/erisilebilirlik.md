# Customization and accessibility

Status — **Approved**

## Principles

Apply [control](../product/vizyon.md) without requiring customization for basic comfort. Defaults must already be readable and operable.

## Decisions

| ID | Topic | Decision | Rationale | Basis |
|---|---|---|---|---|
| 1 | Standard | Target WCAG 2.2 level AA where it applies to a desktop application. | A published standard makes accessibility testable. | Delegated |
| 2 | Keyboard | Make every action available from the keyboard with visible focus. | Keyboard and mouse workflows have equal priority. | Delegated |
| 3 | Shortcuts | Let users change shortcuts, report conflicts and restore defaults. | Fixed shortcuts can clash with the desktop environment. | Delegated |
| 4 | Scaling | Support interface scaling from 80 to 200 percent without losing content. | Displays and eyesight differ. | Delegated |
| 5 | Screen readers | Give controls names, roles and states, and announce completed messages instead of every streamed word. | Continuous announcements make streamed responses unusable. | Delegated |
| 6 | Motion and contrast | Follow the operating system's reduced motion and high contrast preferences. | Users should not have to repeat system preferences. | Delegated |
| 7 | Custom colours | Defer user-created themes beyond v1.0 while supporting the light, dark and high contrast themes. | Arbitrary colours can break contrast and increase testing. | Delegated |
| 8 | Portability | Include layouts, shortcuts and reading preferences in the [settings export](../product/ayarlar.md). | Users can recreate their workspace on another machine. | Delegated |
