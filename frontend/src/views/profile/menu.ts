import type { Component } from 'vue'
import {
  Bell,
  Brush,
  ChatDotRound,
  Coin,
  Collection,
  DataBoard,
  Document,
  Lock,
  Notebook,
  Setting,
} from '@element-plus/icons-vue'

export interface ProfileMenuItem {
  /** Route name, e.g. `profile-overview` */
  name: string
  path: string
  labelKey: string
  icon: Component
}

export interface ProfileMenuGroup {
  labelKey: string
  items: ProfileMenuItem[]
}

export const PROFILE_MENU: ProfileMenuGroup[] = [
  {
    labelKey: 'profile.menu.groupMine',
    items: [
      { name: 'profile-overview', path: '/profile/overview', labelKey: 'profile.menu.overview', icon: DataBoard },
      { name: 'profile-submissions', path: '/profile/submissions', labelKey: 'profile.menu.submissions', icon: Document },
      { name: 'profile-lists', path: '/profile/lists', labelKey: 'profile.menu.lists', icon: Collection },
      { name: 'profile-points', path: '/profile/points', labelKey: 'profile.menu.points', icon: Coin },
      { name: 'profile-notifications', path: '/profile/notifications', labelKey: 'profile.menu.notifications', icon: Bell },
      { name: 'profile-solutions', path: '/profile/solutions', labelKey: 'profile.menu.solutions', icon: Notebook },
      {
        name: 'profile-comments',
        path: '/profile/comments',
        labelKey: 'profile.menu.comments',
        icon: ChatDotRound,
      },
    ],
  },
  {
    labelKey: 'profile.menu.groupSettings',
    items: [
      { name: 'profile-settings', path: '/profile/settings', labelKey: 'profile.menu.settings', icon: Setting },
      {
        name: 'profile-appearance',
        path: '/profile/appearance',
        labelKey: 'profile.menu.appearance',
        icon: Brush,
      },
      { name: 'profile-security', path: '/profile/security', labelKey: 'profile.menu.security', icon: Lock },
    ],
  },
]

/** Forced password-change target (router guard + must_change_password). */
export const FORCE_PASSWORD_PATH = '/profile/security'
