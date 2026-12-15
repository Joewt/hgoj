import type { LocaleMeta } from '../../registry'
import common from './common'
import ui from './ui'
import nav from './nav'
import appearance from './appearance'
import auth from './auth'
import catalog from './catalog'
import home from './home'
import problem from './problem'
import problemDetail from './problemDetail'
import lists from './lists'
import contests from './contests'
import contestDetail from './contestDetail'
import classes from './classes'
import homework from './homework'
import ranklist from './ranklist'
import status from './status'
import submission from './submission'
import profile from './profile'
import points from './points'
import comments from './comments'
import discussions from './discussions'
import notifications from './notifications'
import solutions from './solutions'
import workbench from './workbench'
import errors from './errors'
import admin from './admin'
import adminDashboard from './adminDashboard'
import adminProblems from './adminProblems'
import adminTaxonomy from './adminTaxonomy'
import adminLists from './adminLists'
import adminContests from './adminContests'
import adminUsers from './adminUsers'
import adminAnnouncements from './adminAnnouncements'
import adminJudges from './adminJudges'
import adminPlagiarism from './adminPlagiarism'
import adminRejudge from './adminRejudge'
import adminSettings from './adminSettings'
import adminPoints from './adminPoints'
import adminComments from './adminComments'
import adminLanguages from './adminLanguages'
import adminProblemData from './adminProblemData'
import adminAudit from './adminAudit'
import adminAssets from './adminAssets'
import adminAvatars from './adminAvatars'
import markdownEditor from './markdownEditor'

export const messages = {
  common,
  ui,
  nav,
  appearance,
  auth,
  catalog,
  home,
  problem,
  problemDetail,
  lists,
  contests,
  contestDetail,
  classes,
  homework,
  ranklist,
  status,
  submission,
  profile,
  points,
  comments,
  discussions,
  notifications,
  solutions,
  workbench,
  errors,
  admin,
  adminDashboard,
  adminProblems,
  adminTaxonomy,
  adminLists,
  adminContests,
  adminUsers,
  adminAnnouncements,
  adminJudges,
  adminPlagiarism,
  adminRejudge,
  adminSettings,
  adminPoints,
  adminComments,
  adminLanguages,
  adminProblemData,
  adminAudit,
  adminAssets,
  adminAvatars,
  markdownEditor,
}

export type MessageSchema = typeof messages

export type { LocaleMeta }

export default messages