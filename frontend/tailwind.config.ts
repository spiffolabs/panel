import type { Config } from 'tailwindcss';

export default {
  content: ['./index.html', './src/**/*.{vue,ts}'],
  theme: {
    extend: {
      colors: {
        bg: '#080c0a',
        elev: '#0e1411',
        panel: '#121a16',
        panel2: '#17221c',
        line: '#24322a',
        linehi: '#35473c',
        ink: '#e9f0ea',
        muted: '#93a398',
        faint: '#7f9185',
        orange: { DEFAULT: '#ff6b2c', hi: '#ff8a54' },
        lime: { DEFAULT: '#b8f34a', hi: '#d0ff7a' },
        cyan: { DEFAULT: '#5ad7e8', hi: '#8ceaf5' },
        amber: { DEFAULT: '#ffc247', hi: '#ffd77c' },
        red: { DEFAULT: '#ff5062', hi: '#ff8590' },
        violet: { DEFAULT: '#b58cff', hi: '#ccb2ff' },
      },
      fontFamily: {
        sans: ['"Space Grotesk Variable"', 'Space Grotesk', 'system-ui', 'sans-serif'],
        mono: ['"JetBrains Mono Variable"', 'JetBrains Mono', 'ui-monospace', 'monospace'],
      },
      fontSize: {
        '2xs': ['10px', '14px'],
      },
      borderRadius: {
        DEFAULT: '4px',
        md: '5px',
        lg: '6px',
        xl: '10px',
      },
      boxShadow: {
        card: '0 1px 0 0 rgba(255,255,255,0.025) inset, 0 16px 40px -24px rgba(0,0,0,0.9)',
        glow: '0 0 0 1px rgba(255,107,44,0.35), 0 8px 32px -10px rgba(255,107,44,0.45)',
        'glow-lime': '0 0 14px -2px rgba(184,243,74,0.5)',
        'glow-cyan': '0 0 12px -2px rgba(90,215,232,0.45)',
        lift: '0 24px 70px -20px rgba(0,0,0,0.85)',
      },
      backgroundImage: {
        grid: 'linear-gradient(rgba(233,240,234,0.025) 1px, transparent 1px), linear-gradient(90deg, rgba(233,240,234,0.025) 1px, transparent 1px)',
        'hazard': 'repeating-linear-gradient(135deg, rgba(255,107,44,0.14) 0 6px, transparent 6px 12px)',
      },
      backgroundSize: {
        grid: '32px 32px',
      },
      keyframes: {
        'fade-in': {
          from: { opacity: '0' },
          to: { opacity: '1' },
        },
        'slide-up': {
          from: { opacity: '0', transform: 'translateY(8px)' },
          to: { opacity: '1', transform: 'translateY(0)' },
        },
        'slide-in-right': {
          from: { opacity: '0', transform: 'translateX(24px)' },
          to: { opacity: '1', transform: 'translateX(0)' },
        },
        'pulse-dot': {
          '0%, 100%': { opacity: '1', transform: 'scale(1)' },
          '50%': { opacity: '0.45', transform: 'scale(0.8)' },
        },
        'pulse-ring': {
          '0%': { transform: 'scale(0.7)', opacity: '0.7' },
          '80%, 100%': { transform: 'scale(2.2)', opacity: '0' },
        },
        shimmer: {
          '100%': { transform: 'translateX(100%)' },
        },
        scan: {
          '0%': { transform: 'translateY(-100%)' },
          '100%': { transform: 'translateY(100%)' },
        },
        'toast-in': {
          from: { opacity: '0', transform: 'translateY(10px) scale(0.98)' },
          to: { opacity: '1', transform: 'translateY(0) scale(1)' },
        },
        'progress-indeterminate': {
          '0%': { transform: 'translateX(-100%)' },
          '100%': { transform: 'translateX(250%)' },
        },
        'spin-slow': {
          to: { transform: 'rotate(360deg)' },
        },
      },
      animation: {
        'fade-in': 'fade-in 180ms ease-out both',
        'slide-up': 'slide-up 220ms cubic-bezier(0.16, 1, 0.3, 1) both',
        'slide-in-right': 'slide-in-right 220ms cubic-bezier(0.16, 1, 0.3, 1) both',
        'pulse-dot': 'pulse-dot 2s ease-in-out infinite',
        'pulse-ring': 'pulse-ring 2s ease-out infinite',
        shimmer: 'shimmer 1.6s infinite',
        scan: 'scan 6s linear infinite',
        'toast-in': 'toast-in 200ms cubic-bezier(0.16, 1, 0.3, 1) both',
        'progress-indeterminate': 'progress-indeterminate 1.4s ease-in-out infinite',
        'spin-slow': 'spin-slow 6s linear infinite',
      },
      transitionTimingFunction: {
        snap: 'cubic-bezier(0.16, 1, 0.3, 1)',
      },
    },
  },
  plugins: [],
} satisfies Config;