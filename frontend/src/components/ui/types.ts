import type { Component } from 'vue';

export interface TableColumn {
  key: string;
  label: string;
  width?: string;
  align?: 'left' | 'center' | 'right';
  hideBelow?: 'sm' | 'md' | 'lg' | 'xl';
}

export interface TabItem {
  value: string;
  label: string;
  count?: number;
  icon?: Component;
}