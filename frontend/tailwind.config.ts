import type { Config } from 'tailwindcss';

export default {
  content: ['./index.html', './src/**/*.{vue,ts}'],
  theme: {
    extend: {
      colors: {
        bg: '#171815',
        elev: '#20221c',
        panel: '#20221c',
        panel2: '#292b22',
        inset: '#11130f',
        line: '#3a3b2f',
        linehi: '#555541',
        ink: '#e6e2cf',
        muted: '#b4b19c',
        faint: '#858575',
        orange: { DEFAULT: '#b85d36', hi: '#d47a4d' },
        rust: { DEFAULT: '#b85d36', hi: '#d47a4d' },
        olive: { DEFAULT: '#74784d', hi: '#929761' },
        lime: { DEFAULT: '#8b9b62', hi: '#a5b878' },
        cyan: { DEFAULT: '#829b94', hi: '#a2bab2' },
        amber: { DEFAULT: '#c39a55', hi: '#d7b875' },
        red: { DEFAULT: '#9f4743', hi: '#c0645b' },
        blood: { DEFAULT: '#9f4743', hi: '#c0645b' },
        violet: { DEFAULT: '#9a8067', hi: '#b49a7f' },
        success: { DEFAULT: '#8b9b62', hi: '#a5b878' },
        info: { DEFAULT: '#829b94', hi: '#a2bab2' },
        warning: { DEFAULT: '#c39a55', hi: '#d7b875' },
        danger: { DEFAULT: '#9f4743', hi: '#c0645b' },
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
        md: '4px',
        lg: '6px',
        xl: '8px',
      },
      boxShadow: {
        card: '0 1px 2px rgba(0, 0, 0, 0.25)',
        glow: '0 0 0 1px rgba(184, 93, 54, 0.3)',
        'glow-lime': '0 0 8px -2px rgba(139, 155, 98, 0.45)',
        'glow-cyan': '0 0 8px -2px rgba(130, 155, 148, 0.4)',
        lift: '0 10px 30px rgba(0, 0, 0, 0.28)',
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
