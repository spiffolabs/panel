import type { Config } from 'tailwindcss';

export default {
  content: ['./index.html', './src/**/*.{vue,ts}'],
  theme: {
    extend: {
      colors: {
        bg: '#0f1414',
        elev: '#171d1d',
        panel: '#171d1d',
        panel2: '#202727',
        inset: '#0b1010',
        line: '#34403f',
        linehi: '#52605d',
        ink: '#f2eee3',
        muted: '#c1c8bf',
        faint: '#9aa59d',
        'on-accent': '#101515',
        'on-danger': '#fff4ee',
        overlay: 'rgba(5, 9, 9, 0.82)',
        orange: { DEFAULT: '#d4673b', hi: '#f08a56' },
        rust: { DEFAULT: '#d4673b', hi: '#f08a56' },
        olive: { DEFAULT: '#879e58', hi: '#a8c96f' },
        lime: { DEFAULT: '#a8c96f', hi: '#bfe08a' },
        cyan: { DEFAULT: '#8fc4c1', hi: '#b0dfdb' },
        amber: { DEFAULT: '#e5b85d', hi: '#f2cf85' },
        red: { DEFAULT: '#b94b4b', hi: '#f27a76' },
        blood: { DEFAULT: '#b94b4b', hi: '#f27a76' },
        violet: { DEFAULT: '#c7a27b', hi: '#dfbea0' },
        success: { DEFAULT: '#a8c96f', hi: '#bfe08a' },
        info: { DEFAULT: '#8fc4c1', hi: '#b0dfdb' },
        warning: { DEFAULT: '#e5b85d', hi: '#f2cf85' },
        danger: { DEFAULT: '#b94b4b', hi: '#f27a76' },
      },
      fontFamily: {
        sans: ['"Inter Variable"', 'Inter', 'system-ui', 'sans-serif'],
        brand: ['"Space Grotesk Variable"', 'Space Grotesk', 'system-ui', 'sans-serif'],
        mono: ['"JetBrains Mono Variable"', 'JetBrains Mono', 'ui-monospace', 'monospace'],
      },
      fontSize: {
        '2xs': ['11px', '15px'],
      },
      borderRadius: {
        DEFAULT: '4px',
        md: '4px',
        lg: '6px',
        xl: '8px',
      },
      boxShadow: {
        card: '0 1px 2px rgba(0, 0, 0, 0.28)',
        glow: '0 0 0 1px rgba(212, 103, 59, 0.35)',
        'glow-lime': '0 0 8px -2px rgba(168, 201, 111, 0.45)',
        'glow-cyan': '0 0 8px -2px rgba(143, 196, 193, 0.4)',
        lift: '0 16px 40px rgba(0, 0, 0, 0.42)',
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
          from: { opacity: '0', transform: 'translateY(6px)' },
          to: { opacity: '1', transform: 'translateY(0)' },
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
          from: { backgroundColor: 'rgba(212, 103, 59, 0.12)' },
          to: { backgroundColor: 'transparent' },
        },
      },
      animation: {
        'fade-in': 'fade-in 140ms cubic-bezier(0.2, 0, 0, 1) both',
        'slide-up': 'slide-up 180ms cubic-bezier(0.16, 1, 0.3, 1) both',
        'slide-in-right': 'slide-in-right 220ms cubic-bezier(0.16, 1, 0.3, 1) both',
        'reveal-up': 'reveal-up 180ms cubic-bezier(0.16, 1, 0.3, 1) both',
        'pulse-dot': 'pulse-dot 2.4s ease-in-out infinite',
        'pulse-ring': 'pulse-ring 2.4s ease-out infinite',
        shimmer: 'shimmer 1.8s linear infinite',
        'toast-in': 'toast-in 180ms cubic-bezier(0.16, 1, 0.3, 1) both',
        'progress-indeterminate': 'progress-indeterminate 1.4s ease-in-out infinite',
        'spin-slow': 'spin-slow 6s linear infinite',
        'log-arrive': 'log-arrive 600ms cubic-bezier(0.2, 0, 0, 1) both',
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
