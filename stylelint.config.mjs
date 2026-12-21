// Stylelint config - https://stylelint.io
/** @type {import('stylelint').Config} */
export default {
  extends: ["stylelint-config-standard"],
  // Extra validation of stylelint-disable comments.
  reportDescriptionlessDisables: true,
  reportInvalidScopeDisables: true,
  reportNeedlessDisables: true,
  reportUnscopedDisables: true,
  rules: {
    // Design tokens and BEM-style classes (block__element--modifier).
    "custom-property-pattern": "^[a-z][a-z0-9]*(-[a-z0-9]+)*$",
    "selector-class-pattern": "^[a-z][a-z0-9-]*(__[a-z0-9-]+)?(--[a-z0-9-]+)?$",
    "max-nesting-depth": 2,
    // The UI-SPEC documents every breakpoint as a min/max-width px value, so
    // the stylesheet uses prefix notation consistently (both forms are valid).
    "media-feature-range-notation": "prefix",
    "declaration-property-value-no-unknown": true,
    "media-feature-name-value-no-unknown": true,
    "no-unknown-custom-properties": true,
    // Component-scoped CSS intentionally declares low-specificity selectors
    // after shared element styles; the rule is syntactic and cannot see that.
    "no-descending-specificity": null,
  },
};
