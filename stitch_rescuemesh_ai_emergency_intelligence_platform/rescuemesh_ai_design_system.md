---
name: "RescueMesh AI Design System"
description: "Enterprise geospatial disaster intelligence and emergency coordination design system supporting light and dark operational modes."
---

## Overview

RescueMesh AI is a real-time disaster intelligence, early-warning, and emergency response coordination platform. The interface communicates institutional reliability, calm situational awareness, and high-precision operational clarity under pressure.

The visual language combines **Corporate / Modern** precision with **Tonal Layering** for geospatial telemetry, multi-agent AI operations, and multi-role command workflows. Surfaces default to **Dark Mode** (`#0B172A` Deep Navy and `#17263D` Dark Slate) for 24/7 operations centres, with full **Light Mode** (`#F8FAFC` / `#FFFFFF`) support for daylight field conditions. Severity colors are strictly reserved for meaningful operational status—never decorative accents.

## Colors

The palette anchors on **Deep Navy** (`#0B172A`) and **Dark Slate** (`#17263D`) for authoritative command chrome, paired with **Teal** (`#0D9488`) for interactive focus and geospatial telemetry. **Light Background** (`#F8FAFC`) and **White** (`#FFFFFF`) provide crisp daylight legibility.

Semantic severity tokens—**Critical Red** (`#DC2626`), **High Severity Orange** (`#F97316`), **Warning Amber** (`#F59E0B`), and **Safe Green** (`#16A34A`)—are used exclusively to communicate incident severity, sensor thresholds, and agent verification status, always paired with text labels and icons.

```yaml
colors:
  deep-navy: "#0B172A"
  dark-slate: "#17263D"
  teal: "#0D9488"
  teal-tint: "#E6F4F0"
  light-background: "#F8FAFC"
  pure-white: "#FFFFFF"
  critical-red: "#DC2626"
  critical-container: "#FFEDEA"
  on-critical-container: "#93000B"
  high-severity-orange: "#F97316"
  high-severity-container: "#FFEDE6"
  on-high-severity-container: "#783200"
  warning-amber: "#F59E0B"
  warning-container: "#FFEEDE"
  on-warning-container: "#653E00"
  safe-green: "#16A34A"
  safe-container: "#C5FFC8"
  on-safe-container: "#005320"
  light:
    primary: "#006A61"
    on-primary: "#FFFFFF"
    primary-container: "#89F5E7"
    on-primary-container: "#00201D"
    secondary: "#17263D"
    on-secondary: "#FFFFFF"
    secondary-container: "#D7E3FD"
    on-secondary-container: "#101C2F"
    surface: "#F8FAFC"
    surface-container-low: "#FFFFFF"
    surface-container: "#ECF1FF"
    surface-container-high: "#D8E5E2"
    on-surface: "#0B172A"
    on-surface-variant: "#394760"
    outline: "#697892"
    outline-variant: "#BBC7E0"
  dark:
    primary: "#4CBCAF"
    on-primary: "#00201D"
    primary-container: "#005049"
    on-primary-container: "#89F5E7"
    secondary: "#A0ABC4"
    on-secondary: "#0B172A"
    secondary-container: "#253145"
    on-secondary-container: "#D7E3FD"
    surface: "#0B172A"
    surface-container-low: "#17263D"
    surface-container: "#223148"
    surface-container-high: "#394760"
    on-surface: "#F8FAFC"
    on-surface-variant: "#BBC7E0"
    outline: "#8291AD"
    outline-variant: "#394760"
```

## Typography

The type hierarchy pairs **Alata** for crisp, geometric display and section headings with **Instrument Sans** for high-legibility operational UI copy, tables, and dense telemetry panels. **Spline Sans Mono** is reserved for coordinates, timestamps, sensor IDs, API latencies, and agent trace identifiers, always rendered with `tabular-nums`.

Icons: Lucide

```yaml
typography:
  display-lg:
    fontFamily: "Alata"
    fontSize: 44px
    fontWeight: 400
    lineHeight: 52px
    letterSpacing: -0.5px
  display-lg-mobile:
    fontFamily: "Alata"
    fontSize: 32px
    fontWeight: 400
    lineHeight: 40px
    letterSpacing: -0.25px
  headline-lg:
    fontFamily: "Alata"
    fontSize: 32px
    fontWeight: 400
    lineHeight: 40px
    letterSpacing: -0.25px
  headline-md:
    fontFamily: "Alata"
    fontSize: 24px
    fontWeight: 400
    lineHeight: 32px
    letterSpacing: 0px
  title-lg:
    fontFamily: "Instrument Sans"
    fontSize: 20px
    fontWeight: 600
    lineHeight: 28px
    letterSpacing: 0px
  title-md:
    fontFamily: "Instrument Sans"
    fontSize: 16px
    fontWeight: 600
    lineHeight: 24px
    letterSpacing: 0px
  body-lg:
    fontFamily: "Instrument Sans"
    fontSize: 16px
    fontWeight: 400
    lineHeight: 24px
    letterSpacing: 0px
  body-md:
    fontFamily: "Instrument Sans"
    fontSize: 14px
    fontWeight: 400
    lineHeight: 20px
    letterSpacing: 0px
  label-lg:
    fontFamily: "Instrument Sans"
    fontSize: 14px
    fontWeight: 600
    lineHeight: 20px
    letterSpacing: 0.1px
  label-md:
    fontFamily: "Instrument Sans"
    fontSize: 12px
    fontWeight: 600
    lineHeight: 16px
    letterSpacing: 0.2px
  label-sm:
    fontFamily: "Instrument Sans"
    fontSize: 11px
    fontWeight: 600
    lineHeight: 16px
    letterSpacing: 0.3px
  mono-md:
    fontFamily: "Spline Sans Mono"
    fontSize: 13px
    fontWeight: 400
    lineHeight: 18px
    letterSpacing: 0px
  mono-sm:
    fontFamily: "Spline Sans Mono"
    fontSize: 11px
    fontWeight: 400
    lineHeight: 16px
    letterSpacing: 0px
```

## Layout & Spacing

The application uses a **12-column Fluid Grid** on desktop (`1280px+` max-width `1440px` for marketing, full-bleed split panes for command centres and geospatial maps) collapsing to 4 columns on mobile (`390px`). A strict **4px / 8px** spacing rhythm keeps dense operational tables, map drawers, and form controls aligned.

Command dashboards support **compact** density for incident queues and agent telemetry tables, and **comfortable** density for resident preparedness and public documentation.

```yaml
spacing:
  gutter-xs: 4px
  gutter-sm: 8px
  gutter-md: 16px
  gutter-lg: 24px
  gutter-xl: 32px
  section: 48px
  page-margin: 24px
```

## Elevation & Depth

Hierarchy relies on **Tonal Layering** paired with **Low-Contrast Outlines** (`1px` solid `outline-variant`) rather than heavy drop shadows. In light mode, base canvases use `light-surface` (`#F8FAFC`), elevated cards use `light-surface-container-low` (`#FFFFFF`), and inset telemetry panels use `light-surface-container` (`#ECF1FF`). In dark mode, base canvases use `dark-surface` (`#0B172A`), cards use `dark-surface-container-low` (`#17263D`), and nested panels use `dark-surface-container` (`#223148`). Floating drawers and map popovers use subtle ambient shadows tinted with deep navy.

## Shapes

Corners are crisp and technical: `4px` for dense status badges and table pills, `8px` for buttons, inputs, and telemetry cards, and `12px` for primary dashboard containers and modals. Nested elements step down in radius (`outer - padding`).

```yaml
rounded:
  sm: 4px
  DEFAULT: 8px
  md: 12px
  lg: 16px
  full: 9999px
```

## Motion & Micro-interaction

Motion is restrained, deterministic, and non-decorative. State changes on buttons, filter chips, and toggles complete in `100ms`. Map drawers and incident detail sheets enter smoothly over `220ms` with deceleration easing. Nothing pulses or loops unless representing an active live-telemetry heartbeat or loading skeleton. All animations honour `prefers-reduced-motion`.

```yaml
motion:
  state-change:
    duration: 100ms
    delay: 0ms
    timingFunction: ease-out
  surface-enter:
    duration: 220ms
    delay: 0ms
    timingFunction: cubic-bezier(0.2, 0, 0, 1)
  surface-exit:
    duration: 150ms
    delay: 0ms
    timingFunction: cubic-bezier(0.3, 0, 1, 1)
```

## Voice & Content Strategy

- **Tone of voice:** Calm, factual, direct, and accountable. Avoid hype, marketing superlatives, or vague AI claims. State confidence, uncertainty, and source attribution plainly.
- **Capitalisation:** Sentence case for headings, labels, navigation items, and buttons; uppercase reserved only for 11px status codes or coordinate tags.
- **Terminology:** Use *Incident*, *Warning*, *Sensor Station*, *Shelter*, *Preparedness*, *Evidence Agent*, *Preparedness Agent*, *Coordination Agent*, *Verification Agent*, and *Synthetic Demo Data*.
- **Button and action labels:** Action-oriented verb phrases naming the outcome (e.g., *Approve Task*, *Request Assistance*, *Explore Demo*, *Verify Response*).
- **Empty, loading, and error states:** Every data view provides a skeleton loader, a clear empty state with next action, and a recoverable error banner.
- **Numbers and timestamps:** Use `tabular-nums`, ISO or explicit UTC/local timestamps (e.g., `2026-12-07 02:10 UTC`), and explicit units (`mm/hr`, `m`, `ms`, `%`).

## Components

Component implementations live as individual HTML sticker sheet files in
`components/`. Each file contains the canonical, styled HTML components with
`<!-- COMPONENT: name -->` comment markers. Read each file before use.

- **Alert** → `@components/alert.html` — `alert-info`
- **Badge** → `@components/badge.html` — `badge-numeric`, `badge-dot`
- **Button** → `@components/button.html` — `button-primary`, `button-icon`, `button-with-icon`
- **Card** → `@components/card.html` — `card-elevated`, `card-action`, `card-interactive`, `card-interactive-2`
- **Table** → `@components/table.html` — `table-standard`, `table-interactive`, `table-selectable`
- **Tabs** → `@components/tabs.html` — `tabs-horizontal`, `tabs-with-icon`
