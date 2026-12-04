import { beforeEach, describe, expect, it, vi } from 'vitest'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { i18n, setI18nLanguage } from '@/i18n'
import router from '@/router'
import { api } from '@/api/client'
import ContestScoreboardTable from '@/components/contest/ContestScoreboardTable.vue'
import ScoreboardCellDrawer from '@/components/contest/ScoreboardCellDrawer.vue'
import { defaultRuleConfigFor } from '@/constants/contestPresets'

const stubs = {
  'router-link': { props: ['to'], template: '<a :href="to"><slot /></a>' },
  'el-icon': { template: '<i><slot /></i>' },
  'el-button': { template: '<button type="button"><slot /></button>' },
  'el-input': {
    props: ['modelValue', 'size'],
    emits: ['update:modelValue'],
    template: '<input :value="modelValue" />',
  },
  'el-select': { template: '<select><slot /></select>' },
  'el-option': { template: '<option />' },
  'el-checkbox': { props: ['modelValue', 'size'], template: '<input type="checkbox" />' },
  'el-radio-group': { template: '<div><slot /></div>' },
  'el-radio-button': { template: '<button type="button"><slot /></button>' },
  'el-dropdown': { template: '<div><slot /><slot name="dropdown" /></div>' },
  'el-dropdown-menu': { template: '<div><slot /></div>' },
  'el-dropdown-item': { template: '<div><slot /></div>' },
  'el-alert': { template: '<div class="el-alert"><slot /></div>' },
  'el-tag': { template: '<span class="el-tag"><slot /></span>' },
  'el-tooltip': { template: '<span><slot /></span>' },
  'el-dialog': { props: ['modelValue'], template: '<div v-if="modelValue"><slot /></div>' },
  'el-drawer': { props: ['modelValue'], template: '<div v-if="modelValue" class="drawer"><slot /></div>' },
  'el-descriptions': { template: '<div><slot /></div>' },
  'el-descriptions-item': { template: '<div><slot /></div>' },
  'el-table': { props: ['data'], template: '<div class="el-table" :data-count="data?.length ?? 0"><slot /></div>' },
  'el-table-column': { template: '<div />' },
  'el-skeleton': {
    props: ['loading'],
    template: '<div><slot v-if="loading" name="template" /><slot v-else /></div>',
  },
  'el-skeleton-item': { template: '<span class="sk-item" />' },
}

const directives = { loading: () => {} }

const baseContest = {
  id: 42,
  title: 'HGOJ Regional',
  description_md: '',
  start_at: '2026-12-04T08:00:00Z',
  end_at: '2026-12-04T13:00:00Z',
  scoring_rule: 'acm' as const,
  rule_config: defaultRuleConfigFor('acm'),
  is_public: true,
  freeze_minutes: 60,
  unfrozen_at: null,
  is_rated: true,
  rating_calculated_at: null,
  points_granted_at: null,
  hide_other_submissions: false,
  allowed_language_ids: null,
  is_visible: true,
  created_by: 1,
  created_at: '2026-12-01T00:00:00Z',
  problem_count: 2,
}

describe('Contest scoreboard & cell drawer components', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    setI18nLanguage('zh-CN')
  })

  it('renders ContestScoreboardTable rows, medals, first blood, frozen state, and empty state', () => {
    const empty = mount(ContestScoreboardTable, {
      props: {
        contest: baseContest as never,
        scoreboard: {
          contest_id: 42,
          scoring_rule: 'acm',
          rule_config: defaultRuleConfigFor('acm'),
          is_frozen: false,
          is_manager_live_view: false,
          freeze_start_at: null,
          unfrozen_at: null,
          oi_feedback_hidden: false,
          total_official_count: 0,
          medal_cutoffs: null,
          schools: [],
          problems: [],
          problem_stats: [],
          rows: [],
        },
        canManage: false,
        loading: false,
      },
      global: { plugins: [i18n, router], stubs, directives },
    })
    expect(empty.find('.ui-empty-state').exists()).toBe(true)

    const w = mount(ContestScoreboardTable, {
      props: {
        contest: baseContest as never,
        canManage: true,
        loading: false,
        scoreboard: {
          contest_id: 42,
          scoring_rule: 'acm',
          rule_config: defaultRuleConfigFor('acm'),
          is_frozen: true,
          is_manager_live_view: true,
          freeze_start_at: '2026-12-04T12:00:00Z',
          unfrozen_at: null,
          oi_feedback_hidden: false,
          total_official_count: 2,
          medal_cutoffs: { gold: 1, silver: 1, bronze: 0 },
          schools: ['HNIT'],
          problems: [
            {
              problem_id: 1001,
              label: 'A',
              title: 'A+B',
              score: 100,
              balloon_color: '#ef4444',
              accepted_count: 2,
              submission_count: 3,
              first_blood_user_id: 1,
              first_blood_seconds: 120,
            },
          ],
          problem_stats: [
            {
              problem_id: 1001,
              label: 'A',
              accepted_count: 1,
              attempted_count: 2,
              submission_count: 3,
              first_blood_user_id: 1,
              first_blood_seconds: 120,
            },
          ],
          rows: [
            {
              rank: 1,
              user_id: 1,
              username: 'alice',
              nickname: 'Alice',
              school: 'HNIT',
              is_starred: false,
              is_disqualified: false,
              remark: '',
              medal: 'gold',
              solved_count: 1,
              total_score: 100,
              penalty_seconds: 120,
              last_ac_seconds: 120,
              cells: [
                {
                  problem_id: 1001,
                  label: 'A',
                  accepted: true,
                  is_first_blood: true,
                  attempts: 1,
                  wrong_before_ac: 0,
                  pending_count: 0,
                  first_ac_seconds: 120,
                  score: 100,
                  max_score: 100,
                  pass_rate: 1.0,
                },
              ],
            },
            {
              rank: null,
              user_id: 2,
              username: 'guest',
              nickname: 'Guest Star',
              school: null,
              is_starred: true,
              is_disqualified: false,
              remark: 'unofficial',
              medal: null,
              solved_count: 0,
              total_score: 0,
              penalty_seconds: 0,
              last_ac_seconds: null,
              cells: [
                {
                  problem_id: 1001,
                  label: 'A',
                  accepted: false,
                  is_first_blood: false,
                  attempts: 2,
                  wrong_before_ac: 1,
                  pending_count: 1,
                  first_ac_seconds: null,
                  score: 0,
                  max_score: 100,
                  pass_rate: 0,
                },
              ],
            },
          ],
        },
      },
      global: { plugins: [i18n, router], stubs, directives },
    })

    expect(w.text()).toContain('Alice')
    expect(w.text()).toContain('Guest Star')
    expect(w.text()).toContain('HNIT')
  })

  it('loads cell submissions when ScoreboardCellDrawer opens', async () => {
    const getSpy = vi.spyOn(api, 'GET').mockResolvedValue({
      data: {
        items: [
          {
            id: 500,
            user_id: 1,
            username: 'alice',
            nickname: 'Alice',
            problem_id: 1001,
            problem_title: 'A+B',
            contest_id: 42,
            language_id: 1,
            language_name: 'C++',
            status: 'finished',
            result: 'accepted',
            time_ms: 15,
            memory_kb: 1024,
            pass_rate: 1.0,
            is_masked: false,
            queued_at: '2026-12-04T08:02:00Z',
          },
        ],
        total: 1,
        page: 1,
        page_size: 50,
      },
      error: undefined,
      response: new Response(),
    } as never)

    const w = mount(ScoreboardCellDrawer, {
      props: {
        modelValue: false,
        contestId: 42,
        userId: 1,
        userDisplay: 'Alice',
        problemId: 1001,
        problemLabel: 'A',
      },
      global: { plugins: [i18n, router], stubs, directives },
    })

    expect(getSpy).not.toHaveBeenCalled()
    await w.setProps({ modelValue: true })
    await vi.waitFor(() => expect(getSpy).toHaveBeenCalledTimes(1))
    expect(w.find('.el-table').attributes('data-count')).toBe('1')
  })
})
