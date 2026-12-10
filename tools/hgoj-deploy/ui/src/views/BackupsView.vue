<script setup lang="ts">
import { computed, onMounted } from 'vue'
import Icon from '../components/Icon.vue'
import { formatBytes } from '../format'
import { backupNowFlow, refreshBackups, restoreBackupFlow, state } from '../store'

const busy = computed(() => Boolean(state.task?.running))

onMounted(() => {
  void refreshBackups()
})
</script>

<template>
  <section class="view active">
    <div class="row">
      <span class="muted small">备份包含数据库与题目测试数据；赛前建议创建一次。</span>
      <span class="grow" />
      <button type="button" class="btn primary" :disabled="busy" @click="backupNowFlow">
        <Icon name="save" :size="15" />创建备份
      </button>
      <button type="button" class="btn" :disabled="state.backupsLoading" @click="refreshBackups">
        <Icon name="refresh" :size="15" />刷新
      </button>
    </div>

    <div v-if="state.backupsError" class="banner danger">
      <Icon name="alert" :size="15" />
      <span class="grow">{{ state.backupsError }}</span>
      <button type="button" class="btn sm" @click="refreshBackups">重试</button>
    </div>

    <div class="panel">
      <div class="trow thead bk">
        <div>时间</div><div>名称</div><div>大小</div><div>路径</div>
        <div class="cell-actions">操作</div>
      </div>
      <div v-if="state.backupsLoading" class="empty-state"><span class="boot-spinner" />正在读取备份…</div>
      <div v-for="backup in state.backups" :key="backup.path" class="trow bk">
        <div class="mono tiny">{{ backup.createdAt || '—' }}</div>
        <div class="mono tiny">{{ backup.name }}</div>
        <div>{{ formatBytes(backup.size) }}</div>
        <div class="mono tiny muted" :title="backup.path">{{ backup.path }}</div>
        <div class="cell-actions">
          <button type="button" class="btn sm" :disabled="busy" @click="restoreBackupFlow(backup)">恢复</button>
        </div>
      </div>
      <div v-if="!state.backupsLoading && !state.backups.length" class="empty-state">
        还没有备份，建议现在创建第一个备份。
      </div>
      <div class="table-foot">
        <span>备份包含初始管理员密码，请妥善保管</span>
        <span>恢复会用备份覆盖当前数据库</span>
        <span>赛前 30 分钟建议创建一次</span>
      </div>
    </div>

    <div class="panel danger-zone">
      <div class="panel-head"><h2 class="danger-title">恢复注意事项</h2></div>
      <div class="panel-body">
        <div class="danger-row">
          <div class="grow">
            <strong>恢复期间请勿关闭应用</strong>
            <span>恢复会清空并重写当前数据库；正在判题的提交会丢失，需要重新提交。</span>
          </div>
        </div>
      </div>
    </div>
  </section>
</template>
