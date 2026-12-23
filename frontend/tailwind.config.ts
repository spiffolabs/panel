import type { Config } from 'tailwindcss';

export default {
  content: ['./index.html', './src/**/*.{vue,ts}'],
  theme: {
    extend: {
      colors: {
        bg: '#0d1111',
        elev: '#171b1b',
        panel: '#171b1b',
        panel2: '#242a28',
        inset: '#080c0c',
        line: '#3b4541',
        linehi: '#69746c',
        ink: '#f4f0e5',
        muted: '#c6cbc2',
        faint: '#a5ada4',
        'on-accent': '#fff7ef',
        'on-danger': '#fff4ee',
        overlay: 'rgba(4, 7, 7, 0.86)',
        orange: { DEFAULT: '#c85b35', hi: '#ec8050' },
        rust: { DEFAULT: '#c85b35', hi: '#ec8050', wash: 'rgba(200, 91, 53, 0.14)' },
        olive: { DEFAULT: '#788d4e', hi: '#b2c978', wash: 'rgba(120, 141, 78, 0.14)' },
        lime: { DEFAULT: '#b2c978', hi: '#c8da94' },
        cyan: { DEFAULT: '#83b5b2', hi: '#a6d1ce' },
        amber: { DEFAULT: '#d8aa54', hi: '#eac27a' },
        red: { DEFAULT: '#812d32', hi: '#df706c' },
        blood: {
          DEFAULT: '#812d32',
          hi: '#df706c',
          deep: '#4b1d22',
          wash: 'rgba(129, 45, 50, 0.14)',
        },
        violet: { DEFAULT: '#b99a72', hi: '#d8be9b' },
        khaki: { DEFAULT: '#b99a72', hi: '#d8be9b' },
        success: { DEFAULT: '#b2c978', hi: '#c8da94' },
        info: { DEFAULT: '#83b5b2', hi: '#a6d1ce' },
        warning: { DEFAULT: '#d8aa54', hi: '#eac27a' },
        danger: { DEFAULT: '#812d32', hi: '#df706c' },
      },
      fontFamily: {
        sans: ['"Inter Variable"', 'Inter', 'system-ui', 'sans-serif'],
        brand: ['"Space Grotesk Variable"', 'Space Grotesk', 'system-ui', 'sans-serif'],
        mono: ['"JetBrains Mono Variable"', 'JetBrains Mono', 'ui-monospace', 'monospace'],
      },
      fontSize: {
        '2xs': ['12px', '17px'],
        xs: ['13px', '1.45'],
        sm: ['14px', '1.5'],
        base: ['15px', '1.55'],
      },
      borderRadius: {
        DEFAULT: '4px',
        md: '4px',
        lg: '8px',
        xl: '10px',
      },
      boxShadow: {
        card: '0 1px 2px rgba(0, 0, 0, 0.3)',
        glow: '0 0 0 1px rgba(200, 91, 53, 0.35)',
        'glow-lime': '0 0 8px -2px rgba(178, 201, 120, 0.4)',
        'glow-cyan': '0 0 8px -2px rgba(131, 181, 178, 0.35)',
        lift: '0 18px 44px rgba(0, 0, 0, 0.48)',
        inset: 'inset 0 1px 0 rgba(255, 255, 255, 0.025)',
      },
      backgroundImage: {
        grid: 'none',
      },
      keyframes: {
        'fade-in': {
          from: { opacity: '0' },
          to: { opacity: '1' },
        },
        'slide-up': {
          from: { opacity: '0', transform: 'translateY(8px) scale(0.985)' },
          to: { opacity: '1', transform: 'translateY(0) scale(1)' },
        },
        'slide-in-right': {
          from: { opacity: '0', transform: 'translateX(24px)' },
          to: { opacity: '1', transform: 'translateX(0)' },
        },
        'reveal-up': {
          from: { opacity: '0', transform: 'translateY(7px)' },
          to: { opacity: '1', transform: 'translateY(0)' },
        },
        'incident-in': {
          from: { opacity: '0', transform: 'translateY(-5px)' },
          to: { opacity: '1', transform: 'translateY(0)' },
        },
        'rail-draw': {
          from: { transform: 'scaleY(0)' },
          to: { transform: 'scaleY(1)' },
        },
        'pulse-dot': {
          '0%, 100%': { opacity: '1', transform: 'scale(1)' },
          '50%': { opacity: '0.45', transform: 'scale(0.8)' },
        },
        'pulse-ring': {
          '0%': { transform: 'scale(0.7)', opacity: '0.45' },
          '80%, 100%': { transform: 'scale(2.2)', opacity: '0' },
        },
        shimmer: {
          '100%': { transform: 'translateX(100%)' },
        },
        'toast-in': {
          from: { opacity: '0', transform: 'translateY(8px) scale(0.985)' },
          to: { opacity: '1', transform: 'translateY(0) scale(1)' },
        },
        'progress-indeterminate': {
          '0%': { transform: 'translateX(-100%)' },
          '100%': { transform: 'translateX(250%)' },
        },
        'spin-slow': {
          to: { transform: 'rotate(360deg)' },
        },
        'log-arrive': {
          from: { backgroundColor: 'rgba(129, 45, 50, 0.18)' },
          to: { backgroundColor: 'transparent' },
        },
        'heartbeat-sweep': {
          '0%': { opacity: '0' },
          '18%': { opacity: '1' },
          '100%': { opacity: '0' },
        },
      },
      animation: {
        'fade-in': 'fade-in 140ms cubic-bezier(0.2, 0, 0, 1) both',
        'slide-up': 'slide-up 180ms cubic-bezier(0.16, 1, 0.3, 1) both',
        'slide-in-right': 'slide-in-right 220ms cubic-bezier(0.16, 1, 0.3, 1) both',
        'reveal-up': 'reveal-up 180ms cubic-bezier(0.16, 1, 0.3, 1) both',
        'incident-in': 'incident-in 220ms cubic-bezier(0.16, 1, 0.3, 1) both',
        'rail-draw': 'rail-draw 320ms cubic-bezier(0.16, 1, 0.3, 1) both',
        'pulse-dot': 'pulse-dot 2.4s ease-in-out infinite',
        'pulse-ring': 'pulse-ring 2.4s ease-out infinite',
        shimmer: 'shimmer 1.8s linear infinite',
        'toast-in': 'toast-in 180ms cubic-bezier(0.16, 1, 0.3, 1) both',
        'progress-indeterminate': 'progress-indeterminate 1.4s ease-in-out infinite',
        'spin-slow': 'spin-slow 6s linear infinite',
        'log-arrive': 'log-arrive 500ms cubic-bezier(0.2, 0, 0, 1) both',
        heartbeat: 'heartbeat-sweep 1.2s ease-out both',
      },
      transitionTimingFunction: {
        standard: 'cubic-bezier(0.2, 0, 0, 1)',
        snap: 'cubic-bezier(0.16, 1, 0.3, 1)',
        exit: 'cubic-bezier(0.4, 0, 1, 1)',
      },
    },
  },
  plugins: [],
} satisfies Config;
