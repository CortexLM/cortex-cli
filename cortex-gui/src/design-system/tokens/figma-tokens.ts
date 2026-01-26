/**
 * =============================================================================
 * FIGMA DESIGN TOKENS - Complete Design System (TypeScript)
 * =============================================================================
 *
 * Extracted from Figma designs - 4 screens analysis
 * THEME: Dark mode with Lime accent
 *
 * Usage:
 *   import { figmaTokens } from '@/design-system/tokens/figma-tokens';
 *   const style = { background: figmaTokens.colors.bg.primary };
 *
 * Or use raw values for JS calculations:
 *   import { figmaRawValues } from '@/design-system/tokens/figma-tokens';
 *   const darkerColor = adjustBrightness(figmaRawValues.colors.lime[500], -0.1);
 * =============================================================================
 */

// =============================================================================
// RAW COLOR VALUES (for JS calculations)
// =============================================================================

export const figmaRawValues = {
  colors: {
    // Neutral/Gray scale
    neutral: {
      black: '#000000',
      950: '#0A0A0A',
      900: '#0D0D0D',
      850: '#111111',
      800: '#121212',
      750: '#171717',
      700: '#1A1A1A',
      650: '#1E1E1E',
      600: '#222222',
      550: '#262626',
      500: '#2A2A2A',
      450: '#333333',
      400: '#404040',
      350: '#4D4D4D',
      300: '#666666',
      250: '#737373',
      200: '#808080',
      150: '#999999',
      100: '#A0A0A0',
      50: '#B3B3B3',
      white: '#FFFFFF',
    },

    // Lime accent palette
    lime: {
      50: '#F7FFE5',
      100: '#EEFFCC',
      200: '#DDFF99',
      300: '#CCFF66',
      400: '#BBFF33',
      500: '#BFFF00', // Primary accent
      600: '#A6E600', // Hover
      700: '#8FCC00', // Pressed
      800: '#739900',
      900: '#5C7A00',
    },

    // Success (Green)
    success: {
      50: '#ECFDF5',
      100: '#D1FAE5',
      200: '#A7F3D0',
      300: '#6EE7B7',
      400: '#34D399',
      500: '#10B981',
      600: '#059669',
      700: '#047857',
    },

    // Error (Red)
    error: {
      50: '#FEF2F2',
      100: '#FEE2E2',
      200: '#FECACA',
      300: '#FCA5A5',
      400: '#F87171',
      500: '#EF4444',
      600: '#DC2626',
      700: '#B91C1C',
    },

    // Warning (Orange/Yellow)
    warning: {
      50: '#FFFBEB',
      100: '#FEF3C7',
      200: '#FDE68A',
      300: '#FCD34D',
      400: '#FBBF24',
      500: '#F59E0B',
      600: '#D97706',
      700: '#B45309',
    },

    // Info (Blue)
    info: {
      50: '#EFF6FF',
      100: '#DBEAFE',
      200: '#BFDBFE',
      300: '#93C5FD',
      400: '#60A5FA',
      500: '#3B82F6',
      600: '#2563EB',
      700: '#1D4ED8',
    },
  },

  spacing: {
    0: 0,
    px: 1,
    0.5: 2,
    1: 4,
    1.5: 6,
    2: 8,
    2.5: 10,
    3: 12,
    3.5: 14,
    4: 16,
    5: 20,
    6: 24,
    7: 28,
    8: 32,
    9: 36,
    10: 40,
    11: 44,
    12: 48,
    14: 56,
    16: 64,
    20: 80,
    24: 96,
    28: 112,
    32: 128,
  },

  radius: {
    none: 0,
    sm: 4,
    md: 8,
    lg: 12,
    xl: 16,
    '2xl': 20,
    '3xl': 24,
    full: 9999,
  },

  fontSize: {
    xs: 12,
    sm: 14,
    base: 16,
    lg: 17,
    xl: 20,
    '2xl': 24,
    '3xl': 32,
    '4xl': 40,
    '5xl': 48,
  },

  fontWeight: {
    regular: 400,
    medium: 500,
    semibold: 600,
    bold: 700,
  },

  lineHeight: {
    none: 1,
    tight: 1.2,
    snug: 1.375,
    normal: 1.5,
    relaxed: 1.625,
    loose: 1.75,
  },

  iconSize: {
    xs: 12,
    sm: 16,
    md: 20,
    lg: 24,
    xl: 32,
    '2xl': 40,
    '3xl': 48,
  },

  zIndex: {
    base: 0,
    docked: 10,
    dropdown: 100,
    sticky: 200,
    banner: 300,
    overlay: 400,
    modal: 500,
    popover: 600,
    tooltip: 700,
    toast: 800,
    max: 9999,
  },

  duration: {
    instant: 50,
    fast: 100,
    normal: 200,
    slow: 300,
    slower: 500,
  },

  dimensions: {
    input: {
      sm: 32,
      md: 40,
      lg: 48,
    },
    button: {
      sm: 32,
      md: 40,
      lg: 48,
    },
    tab: 44,
    titlebar: 40,
    statusbar: 24,
    navbar: 56,
    sidebar: {
      sm: 220,
      md: 280,
      lg: 320,
    },
    activitybar: 48,
    modal: {
      sm: 400,
      md: 560,
      lg: 720,
      xl: 900,
    },
    scrollbar: 8,
  },
} as const;

// =============================================================================
// CSS VARIABLE REFERENCES (for use in styles)
// =============================================================================

export const figmaTokens = {
  colors: {
    // Background colors
    bg: {
      primary: 'var(--figma-bg-primary)',
      secondary: 'var(--figma-bg-secondary)',
      tertiary: 'var(--figma-bg-tertiary)',
      elevated: 'var(--figma-bg-elevated)',
      hover: 'var(--figma-bg-hover)',
      active: 'var(--figma-bg-active)',
      overlay: 'var(--figma-bg-overlay)',
      backdrop: 'var(--figma-bg-backdrop)',
    },

    // Text colors
    text: {
      primary: 'var(--figma-text-primary)',
      secondary: 'var(--figma-text-secondary)',
      tertiary: 'var(--figma-text-tertiary)',
      muted: 'var(--figma-text-muted)',
      disabled: 'var(--figma-text-disabled)',
      placeholder: 'var(--figma-text-placeholder)',
      inverse: 'var(--figma-text-inverse)',
      link: 'var(--figma-text-link)',
      linkHover: 'var(--figma-text-link-hover)',
    },

    // Accent colors (Lime)
    accent: {
      primary: 'var(--figma-accent-primary)',
      hover: 'var(--figma-accent-hover)',
      pressed: 'var(--figma-accent-pressed)',
      muted: 'var(--figma-accent-muted)',
      glow: 'var(--figma-accent-glow)',
      text: 'var(--figma-accent-text)',
    },

    // Semantic state colors
    state: {
      success: 'var(--figma-success)',
      successHover: 'var(--figma-success-hover)',
      successBg: 'var(--figma-success-bg)',
      error: 'var(--figma-error)',
      errorHover: 'var(--figma-error-hover)',
      errorBg: 'var(--figma-error-bg)',
      warning: 'var(--figma-warning)',
      warningHover: 'var(--figma-warning-hover)',
      warningBg: 'var(--figma-warning-bg)',
      info: 'var(--figma-info)',
      infoHover: 'var(--figma-info-hover)',
      infoBg: 'var(--figma-info-bg)',
    },

    // Border colors
    border: {
      default: 'var(--figma-border-default)',
      hover: 'var(--figma-border-hover)',
      focus: 'var(--figma-border-focus)',
      error: 'var(--figma-border-error)',
      success: 'var(--figma-border-success)',
      subtle: 'var(--figma-border-subtle)',
      strong: 'var(--figma-border-strong)',
    },

    // Syntax highlighting
    syntax: {
      keyword: 'var(--figma-syntax-keyword)',
      string: 'var(--figma-syntax-string)',
      number: 'var(--figma-syntax-number)',
      comment: 'var(--figma-syntax-comment)',
      function: 'var(--figma-syntax-function)',
      variable: 'var(--figma-syntax-variable)',
      type: 'var(--figma-syntax-type)',
      constant: 'var(--figma-syntax-constant)',
      operator: 'var(--figma-syntax-operator)',
      bracket: 'var(--figma-syntax-bracket)',
    },
  },

  // Typography
  typography: {
    fontFamily: {
      sans: 'var(--figma-font-sans)',
      mono: 'var(--figma-font-mono)',
    },
    fontSize: {
      xs: 'var(--figma-text-xs)',
      sm: 'var(--figma-text-sm)',
      base: 'var(--figma-text-base)',
      lg: 'var(--figma-text-lg)',
      xl: 'var(--figma-text-xl)',
      '2xl': 'var(--figma-text-2xl)',
      '3xl': 'var(--figma-text-3xl)',
      '4xl': 'var(--figma-text-4xl)',
      '5xl': 'var(--figma-text-5xl)',
    },
    fontWeight: {
      regular: 'var(--figma-font-regular)',
      medium: 'var(--figma-font-medium)',
      semibold: 'var(--figma-font-semibold)',
      bold: 'var(--figma-font-bold)',
    },
    lineHeight: {
      none: 'var(--figma-leading-none)',
      tight: 'var(--figma-leading-tight)',
      snug: 'var(--figma-leading-snug)',
      normal: 'var(--figma-leading-normal)',
      relaxed: 'var(--figma-leading-relaxed)',
      loose: 'var(--figma-leading-loose)',
    },
    letterSpacing: {
      tighter: 'var(--figma-tracking-tighter)',
      tight: 'var(--figma-tracking-tight)',
      normal: 'var(--figma-tracking-normal)',
      wide: 'var(--figma-tracking-wide)',
      wider: 'var(--figma-tracking-wider)',
    },
  },

  // Spacing
  spacing: {
    0: 'var(--figma-space-0)',
    px: 'var(--figma-space-px)',
    0.5: 'var(--figma-space-0-5)',
    1: 'var(--figma-space-1)',
    1.5: 'var(--figma-space-1-5)',
    2: 'var(--figma-space-2)',
    2.5: 'var(--figma-space-2-5)',
    3: 'var(--figma-space-3)',
    3.5: 'var(--figma-space-3-5)',
    4: 'var(--figma-space-4)',
    5: 'var(--figma-space-5)',
    6: 'var(--figma-space-6)',
    7: 'var(--figma-space-7)',
    8: 'var(--figma-space-8)',
    9: 'var(--figma-space-9)',
    10: 'var(--figma-space-10)',
    11: 'var(--figma-space-11)',
    12: 'var(--figma-space-12)',
    14: 'var(--figma-space-14)',
    16: 'var(--figma-space-16)',
    20: 'var(--figma-space-20)',
    24: 'var(--figma-space-24)',
    28: 'var(--figma-space-28)',
    32: 'var(--figma-space-32)',
  },

  // Border radius
  radius: {
    none: 'var(--figma-radius-none)',
    sm: 'var(--figma-radius-sm)',
    md: 'var(--figma-radius-md)',
    lg: 'var(--figma-radius-lg)',
    xl: 'var(--figma-radius-xl)',
    '2xl': 'var(--figma-radius-2xl)',
    '3xl': 'var(--figma-radius-3xl)',
    full: 'var(--figma-radius-full)',
  },

  // Shadows
  shadows: {
    sm: 'var(--figma-shadow-sm)',
    md: 'var(--figma-shadow-md)',
    lg: 'var(--figma-shadow-lg)',
    xl: 'var(--figma-shadow-xl)',
    '2xl': 'var(--figma-shadow-2xl)',
    inner: 'var(--figma-shadow-inner)',
    elevation: {
      1: 'var(--figma-elevation-1)',
      2: 'var(--figma-elevation-2)',
      3: 'var(--figma-elevation-3)',
      4: 'var(--figma-elevation-4)',
    },
    glow: {
      accent: 'var(--figma-glow-accent)',
      success: 'var(--figma-glow-success)',
      error: 'var(--figma-glow-error)',
    },
  },

  // Icon sizes
  iconSize: {
    xs: 'var(--figma-icon-xs)',
    sm: 'var(--figma-icon-sm)',
    md: 'var(--figma-icon-md)',
    lg: 'var(--figma-icon-lg)',
    xl: 'var(--figma-icon-xl)',
    '2xl': 'var(--figma-icon-2xl)',
    '3xl': 'var(--figma-icon-3xl)',
  },

  // Z-index
  zIndex: {
    base: 'var(--figma-z-base)',
    docked: 'var(--figma-z-docked)',
    dropdown: 'var(--figma-z-dropdown)',
    sticky: 'var(--figma-z-sticky)',
    banner: 'var(--figma-z-banner)',
    overlay: 'var(--figma-z-overlay)',
    modal: 'var(--figma-z-modal)',
    popover: 'var(--figma-z-popover)',
    tooltip: 'var(--figma-z-tooltip)',
    toast: 'var(--figma-z-toast)',
    max: 'var(--figma-z-max)',
  },

  // Transitions
  transitions: {
    fast: 'var(--figma-transition-fast)',
    normal: 'var(--figma-transition-normal)',
    slow: 'var(--figma-transition-slow)',
    slower: 'var(--figma-transition-slower)',
  },

  // Easing
  easing: {
    in: 'var(--figma-ease-in)',
    out: 'var(--figma-ease-out)',
    inOut: 'var(--figma-ease-in-out)',
    bounce: 'var(--figma-ease-bounce)',
  },

  // Durations
  duration: {
    instant: 'var(--figma-duration-instant)',
    fast: 'var(--figma-duration-fast)',
    normal: 'var(--figma-duration-normal)',
    slow: 'var(--figma-duration-slow)',
    slower: 'var(--figma-duration-slower)',
  },

  // Layout dimensions
  dimensions: {
    input: {
      sm: 'var(--figma-height-input-sm)',
      md: 'var(--figma-height-input)',
      lg: 'var(--figma-height-input-lg)',
    },
    button: {
      sm: 'var(--figma-height-button-sm)',
      md: 'var(--figma-height-button)',
      lg: 'var(--figma-height-button-lg)',
    },
    tab: 'var(--figma-height-tab)',
    titlebar: 'var(--figma-height-titlebar)',
    statusbar: 'var(--figma-height-statusbar)',
    navbar: 'var(--figma-height-navbar)',
    sidebar: {
      sm: 'var(--figma-width-sidebar-sm)',
      md: 'var(--figma-width-sidebar)',
      lg: 'var(--figma-width-sidebar-lg)',
    },
    activitybar: 'var(--figma-width-activitybar)',
    modal: {
      sm: 'var(--figma-width-modal-sm)',
      md: 'var(--figma-width-modal-md)',
      lg: 'var(--figma-width-modal-lg)',
      xl: 'var(--figma-width-modal-xl)',
    },
    scrollbar: 'var(--figma-scrollbar-width)',
  },

  // Component-specific tokens
  components: {
    // Input tokens
    input: {
      bg: 'var(--figma-input-bg)',
      bgHover: 'var(--figma-input-bg-hover)',
      bgFocus: 'var(--figma-input-bg-focus)',
      bgDisabled: 'var(--figma-input-bg-disabled)',
      border: 'var(--figma-input-border)',
      borderHover: 'var(--figma-input-border-hover)',
      borderFocus: 'var(--figma-input-border-focus)',
      borderError: 'var(--figma-input-border-error)',
      text: 'var(--figma-input-text)',
      placeholder: 'var(--figma-input-placeholder)',
      radius: 'var(--figma-input-radius)',
    },

    // Button tokens
    button: {
      primary: {
        bg: 'var(--figma-btn-primary-bg)',
        bgHover: 'var(--figma-btn-primary-bg-hover)',
        bgActive: 'var(--figma-btn-primary-bg-active)',
        text: 'var(--figma-btn-primary-text)',
        border: 'var(--figma-btn-primary-border)',
      },
      secondary: {
        bg: 'var(--figma-btn-secondary-bg)',
        bgHover: 'var(--figma-btn-secondary-bg-hover)',
        bgActive: 'var(--figma-btn-secondary-bg-active)',
        text: 'var(--figma-btn-secondary-text)',
        border: 'var(--figma-btn-secondary-border)',
      },
      ghost: {
        bg: 'var(--figma-btn-ghost-bg)',
        bgHover: 'var(--figma-btn-ghost-bg-hover)',
        bgActive: 'var(--figma-btn-ghost-bg-active)',
        text: 'var(--figma-btn-ghost-text)',
        border: 'var(--figma-btn-ghost-border)',
      },
      danger: {
        bg: 'var(--figma-btn-danger-bg)',
        bgHover: 'var(--figma-btn-danger-bg-hover)',
        bgActive: 'var(--figma-btn-danger-bg-active)',
        text: 'var(--figma-btn-danger-text)',
        border: 'var(--figma-btn-danger-border)',
      },
    },

    // Card tokens
    card: {
      bg: 'var(--figma-card-bg)',
      bgHover: 'var(--figma-card-bg-hover)',
      border: 'var(--figma-card-border)',
      borderHover: 'var(--figma-card-border-hover)',
      radius: 'var(--figma-card-radius)',
      shadow: 'var(--figma-card-shadow)',
    },

    // Modal tokens
    modal: {
      bg: 'var(--figma-modal-bg)',
      border: 'var(--figma-modal-border)',
      radius: 'var(--figma-modal-radius)',
      shadow: 'var(--figma-modal-shadow)',
      overlay: 'var(--figma-modal-overlay)',
    },

    // Dropdown tokens
    dropdown: {
      bg: 'var(--figma-dropdown-bg)',
      border: 'var(--figma-dropdown-border)',
      radius: 'var(--figma-dropdown-radius)',
      shadow: 'var(--figma-dropdown-shadow)',
      itemHover: 'var(--figma-dropdown-item-hover)',
      itemActive: 'var(--figma-dropdown-item-active)',
    },

    // Tooltip tokens
    tooltip: {
      bg: 'var(--figma-tooltip-bg)',
      border: 'var(--figma-tooltip-border)',
      text: 'var(--figma-tooltip-text)',
      radius: 'var(--figma-tooltip-radius)',
      shadow: 'var(--figma-tooltip-shadow)',
    },

    // Toast tokens
    toast: {
      bg: 'var(--figma-toast-bg)',
      border: 'var(--figma-toast-border)',
      radius: 'var(--figma-toast-radius)',
      shadow: 'var(--figma-toast-shadow)',
    },

    // Tab tokens
    tab: {
      bg: 'var(--figma-tab-bg)',
      bgHover: 'var(--figma-tab-bg-hover)',
      bgActive: 'var(--figma-tab-bg-active)',
      text: 'var(--figma-tab-text)',
      textHover: 'var(--figma-tab-text-hover)',
      textActive: 'var(--figma-tab-text-active)',
      indicator: 'var(--figma-tab-indicator)',
    },

    // Scrollbar tokens
    scrollbar: {
      track: 'var(--figma-scrollbar-track)',
      thumb: 'var(--figma-scrollbar-thumb)',
      thumbHover: 'var(--figma-scrollbar-thumb-hover)',
      width: 'var(--figma-scrollbar-width)',
      radius: 'var(--figma-scrollbar-radius)',
    },

    // Badge tokens
    badge: {
      bg: 'var(--figma-badge-bg)',
      text: 'var(--figma-badge-text)',
      radius: 'var(--figma-badge-radius)',
    },

    // Avatar tokens
    avatar: {
      bg: 'var(--figma-avatar-bg)',
      border: 'var(--figma-avatar-border)',
      radius: 'var(--figma-avatar-radius)',
    },

    // Divider tokens
    divider: {
      color: 'var(--figma-divider-color)',
      strong: 'var(--figma-divider-strong)',
    },

    // Switch/Toggle tokens
    switch: {
      bgOff: 'var(--figma-switch-bg-off)',
      bgOn: 'var(--figma-switch-bg-on)',
      thumb: 'var(--figma-switch-thumb)',
      border: 'var(--figma-switch-border)',
    },

    // Checkbox/Radio tokens
    checkbox: {
      bg: 'var(--figma-checkbox-bg)',
      bgChecked: 'var(--figma-checkbox-bg-checked)',
      border: 'var(--figma-checkbox-border)',
      borderChecked: 'var(--figma-checkbox-border-checked)',
      check: 'var(--figma-checkbox-check)',
    },

    // Progress tokens
    progress: {
      bg: 'var(--figma-progress-bg)',
      fill: 'var(--figma-progress-fill)',
      radius: 'var(--figma-progress-radius)',
    },

    // Skeleton tokens
    skeleton: {
      base: 'var(--figma-skeleton-base)',
      highlight: 'var(--figma-skeleton-highlight)',
    },
  },
} as const;

// =============================================================================
// TYPE DEFINITIONS
// =============================================================================

export type FigmaTokens = typeof figmaTokens;
export type FigmaRawValues = typeof figmaRawValues;
export type FigmaColors = typeof figmaTokens.colors;
export type FigmaTypography = typeof figmaTokens.typography;
export type FigmaSpacing = typeof figmaTokens.spacing;
export type FigmaComponents = typeof figmaTokens.components;

// Specific color types
export type FigmaBackgroundColor = keyof typeof figmaTokens.colors.bg;
export type FigmaTextColor = keyof typeof figmaTokens.colors.text;
export type FigmaAccentColor = keyof typeof figmaTokens.colors.accent;
export type FigmaStateColor = keyof typeof figmaTokens.colors.state;
export type FigmaBorderColor = keyof typeof figmaTokens.colors.border;

// Spacing types
export type FigmaSpacingKey = keyof typeof figmaTokens.spacing;

// Typography types
export type FigmaFontSize = keyof typeof figmaTokens.typography.fontSize;
export type FigmaFontWeight = keyof typeof figmaTokens.typography.fontWeight;
export type FigmaLineHeight = keyof typeof figmaTokens.typography.lineHeight;

// Radius types
export type FigmaRadius = keyof typeof figmaTokens.radius;

// Z-index types
export type FigmaZIndex = keyof typeof figmaTokens.zIndex;

// =============================================================================
// HELPER FUNCTIONS
// =============================================================================

/**
 * Get a CSS variable reference by path
 * @example getToken('colors.bg.primary') => 'var(--figma-bg-primary)'
 */
export function getToken<T extends keyof FigmaTokens>(
  category: T,
  ...path: string[]
): string {
  let value: unknown = figmaTokens[category];
  for (const key of path) {
    if (value && typeof value === 'object' && key in value) {
      value = (value as Record<string, unknown>)[key];
    } else {
      console.warn(`Token not found: ${category}.${path.join('.')}`);
      return '';
    }
  }
  return typeof value === 'string' ? value : '';
}

/**
 * Get a raw value by path (for JS calculations)
 * @example getRawValue('colors.lime.500') => '#BFFF00'
 */
export function getRawValue<T extends keyof FigmaRawValues>(
  category: T,
  ...path: string[]
): string | number {
  let value: unknown = figmaRawValues[category];
  for (const key of path) {
    if (value && typeof value === 'object' && key in value) {
      value = (value as Record<string, unknown>)[key];
    } else {
      console.warn(`Raw value not found: ${category}.${path.join('.')}`);
      return '';
    }
  }
  return value as string | number;
}

/**
 * Convert spacing number to pixel string
 * @example spacingToPx(4) => '16px'
 */
export function spacingToPx(
  key: keyof typeof figmaRawValues.spacing
): string {
  return `${figmaRawValues.spacing[key]}px`;
}

/**
 * Convert radius key to pixel string
 * @example radiusToPx('md') => '8px'
 */
export function radiusToPx(
  key: keyof typeof figmaRawValues.radius
): string {
  const value = figmaRawValues.radius[key];
  return value === 9999 ? '9999px' : `${value}px`;
}

// =============================================================================
// DEFAULT EXPORT
// =============================================================================

export default figmaTokens;
