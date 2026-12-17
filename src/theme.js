import { Hct, MaterialDynamicColors, SchemeTonalSpot, argbFromHex, hexFromArgb } from '@material/material-color-utilities'

const roles = {
  primary: 'primary',
  'on-primary': 'onPrimary',
  'primary-container': 'primaryContainer',
  'on-primary-container': 'onPrimaryContainer',
  'secondary-container': 'secondaryContainer',
  'on-secondary-container': 'onSecondaryContainer',
  tertiary: 'tertiary',
  surface: 'surface',
  'surface-container': 'surfaceContainer',
  'surface-high': 'surfaceContainerHigh',
  'surface-highest': 'surfaceContainerHighest',
  'on-surface': 'onSurface',
  'on-surface-variant': 'onSurfaceVariant',
  outline: 'outline',
  'outline-variant': 'outlineVariant',
  error: 'error',
  'on-error': 'onError',
  'error-container': 'errorContainer',
  'on-error-container': 'onErrorContainer',
  'inverse-surface': 'inverseSurface',
  'inverse-on-surface': 'inverseOnSurface'
}

export function applyTheme(seed, dark) {
  const colors = new MaterialDynamicColors()
  const scheme = new SchemeTonalSpot(Hct.fromInt(argbFromHex(seed)), dark, 0)
  for (const [token, role] of Object.entries(roles)) {
    document.documentElement.style.setProperty(`--md-${token}`, hexFromArgb(colors[role]().getArgb(scheme)))
  }
}
