# Accessibility conformance report (draft)

This draft follows the Voluntary Product Accessibility Template (VPAT) 2.5Rev, INT edition: WCAG 2.2, the
revised Section 508 standards and EN 301 549 v3.2.1. It becomes a report once people have done the checks
it lists as not done.

- **Product:** the Qordia runtime, its own modules and its copilot, before version 1.0, on Windows 11.
- **Date:** December 2026.
- **Not covered:** the apps on a desk, themes other than the default one, and macOS.
- **How it was evaluated:** with axe-core 4.14 in light, dark and a contrast theme, with Tab and the keys of
  each control, at the width of a phone and with WCAG's wider text spacing, and by reading the code. The tests
  are in [Accessibility](accessibility.md#how-qordia-is-checked).
- **Not done yet:** listening with Narrator, NVDA, JAWS or VoiceOver, and tests with people with disabilities.

**Terms.** *Supports*: at least one way to do it meets the criterion, with no known defect. *Partially
supports*: some of it does not. *Does not support*: most of it does not. *Not applicable*: the product has
nothing that the criterion is about.

## WCAG 2.2, level A

| Criterion | Conformance | Remarks |
|---|---|---|
| 1.1.1 Non-text content | Supports | Icons without text have names. Decorative ones are hidden from screen readers. |
| 1.2.1 Audio-only and video-only, 1.2.2 Captions, 1.2.3 Audio description | Not applicable | There is no recorded media. |
| 1.3.1 Info and relationships | Supports | Headings, lists, tables, groups, labels and tabs are in the markup. |
| 1.3.2 Meaningful sequence | Supports | |
| 1.3.3 Sensory characteristics | Supports | |
| 1.4.1 Use of colour | Supports | Channels show their number as well as their colour. |
| 1.4.2 Audio control | Supports | The only sound is the theme's, for a notification. A setting turns it off. |
| 2.1.1 Keyboard | Supports | |
| 2.1.2 No keyboard trap | Supports | |
| 2.1.4 Character key shortcuts | Supports | No command has a key that types a character. The user can change each key. |
| 2.2.1 Timing adjustable | Partially supports | Notifications can show for up to an hour, and stay in the history. A desk whose administrator locks it when idle gives no warning first. Nothing is lost: the user signs in again to go on. |
| 2.2.2 Pause, stop, hide | Supports | Nothing moves by itself. |
| 2.3.1 Three flashes | Supports | |
| 2.4.1 Bypass blocks | Not applicable | Each window has one page, with no block that repeats. |
| 2.4.2 Page titled | Supports | |
| 2.4.3 Focus order | Supports | |
| 2.4.4 Link purpose | Supports | |
| 2.5.1 Pointer gestures | Supports | |
| 2.5.2 Pointer cancellation | Supports | |
| 2.5.3 Label in name | Supports | |
| 2.5.4 Motion actuation | Not applicable | |
| 3.1.1 Language of page | Supports | Each page names the language of its strings. |
| 3.2.1 On focus, 3.2.2 On input | Supports | Settings apply as they change, and change nothing else. |
| 3.2.6 Consistent help | Not applicable | The windows offer no help. |
| 3.3.1 Error identification | Supports | |
| 3.3.2 Labels or instructions | Supports | |
| 3.3.7 Redundant entry | Supports | |
| 4.1.1 Parsing | Supports | WCAG 2.2 withdrew it. |
| 4.1.2 Name, role, value | Supports | By axe. How screen readers say them was not evaluated yet. |

## WCAG 2.2, level AA

| Criterion | Conformance | Remarks |
|---|---|---|
| 1.2.4 Live captions, 1.2.5 Audio description | Not applicable | |
| 1.3.4 Orientation | Supports | |
| 1.3.5 Identify input purpose | Not applicable | No field asks for the user's own data. |
| 1.4.3 Contrast (minimum) | Supports | In the default theme. `qordia theme validate` checks others. |
| 1.4.4 Resize text | Supports | By the display's scale, which every window follows. Windows with a title bar [also zoom](accessibility.md#for-people-who-use-a-desk). |
| 1.4.5 Images of text | Supports | Only logos. |
| 1.4.10 Reflow | Supports | At 320 CSS pixels only the inspector's tables need scrolling both ways, which the criterion allows. |
| 1.4.11 Non-text contrast | Supports | |
| 1.4.12 Text spacing | Supports | |
| 1.4.13 Content on hover or focus | Supports | Only the system's tooltips. |
| 2.4.5 Multiple ways | Not applicable | There is no set of pages. |
| 2.4.6 Headings and labels | Supports | |
| 2.4.7 Focus visible | Supports | In contrast themes too. |
| 2.4.11 Focus not obscured | Supports | |
| 2.5.7 Dragging movements | Partially supports | The dock is moved by dragging or by the arrow keys. With single presses, the user can only put the dock on an edge, in the settings. Windows [snap together](windows.md#without-the-mouse) and become [tabs](windows.md#from-the-keyboard) by dragging, or with single presses in the menus of the window and the tab. |
| 2.5.8 Target size (minimum) | Supports | |
| 3.1.2 Language of parts | Supports | |
| 3.2.3 Consistent navigation, 3.2.4 Consistent identification | Supports | |
| 3.3.3 Error suggestion | Supports | Settings say which values they take. |
| 3.3.4 Error prevention | Supports | Deleting a saved workspace asks first, and the launcher says when a name replaces one. The desk makes no legal or financial commitment. Apps may. |
| 3.3.8 Accessible authentication | Supports | Users sign in on their provider's page in their own browser, where password managers work. |
| 4.1.3 Status messages | Partially supports | Results, errors and notifications are announced. A notification in a window that is not in front may not be read: see [With a screen reader](accessibility.md#for-people-who-use-a-desk). |

## Revised Section 508

| Chapter | Conformance | Remarks |
|---|---|---|
| 3: functional performance criteria (302) | Partially supports | 302.1 and 302.2, without vision and with limited vision, were not evaluated with people. 302.3: channels have numbers. 302.4 to 302.6, hearing and speech: nothing needs them. 302.7 to 302.9: see 2.5.7, 2.5.8 and 2.2.1 above. |
| 4: hardware | Not applicable | |
| 5: software, 501 and 504 | See WCAG above | 504, authoring tools, is not applicable. |
| 5: software, 502 | Partially supports | WebView2 gives the pages to assistive technology through UI Automation. How each one uses that was not evaluated yet. The desk disturbs no accessibility feature of the system. |
| 5: software, 503 | Partially supports | The desk follows the system's colours, contrast, motion and display scale. Whether it follows Windows's separate text size was not evaluated. 503.4, captions, is not applicable. |
| 6: support documentation and services | Supports | The docs are web pages. [Accessibility](accessibility.md) lists what helps. |

## EN 301 549

| Clause | Conformance | Remarks |
|---|---|---|
| 4: functional performance statements | Partially supports | As for Section 508, chapter 3. |
| 5: generic requirements | Supports | 5.3, biometrics, 5.5, operable parts, and 5.6 to 5.9, about keys, are the computer's. |
| 6: two-way voice, 7: video, 8: hardware | Not applicable | |
| 9: web, 10: documents outside the web | Not applicable | The product is software: see clause 11. |
| 11.1 to 11.4: WCAG in software | See WCAG above | EN 301 549 v3.2.1 names WCAG 2.1. WCAG 2.2 contains it. |
| 11.5: interoperability with assistive technology | Partially supports | As for Section 508, 502. |
| 11.6: documented accessibility usage | Supports | |
| 11.7: user preferences | Partially supports | As for Section 508, 503. |
| 11.8: authoring tools | Not applicable | |
| 12: documentation and support services | Supports | |
| 13: relay and emergency services | Not applicable | |
