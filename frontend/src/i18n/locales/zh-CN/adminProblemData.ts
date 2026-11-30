export default {
  title: '题目 #{id} 测试数据与 SPJ',
  actions: {
    backToList: '返回题目列表',
    downloadPackage: '下载当前数据包',
  },
  upload: {
    testdataTitle: '上传测试数据 (.zip)',
    testdataHint:
      '压缩包需包含成对的 {inFile} / {outFile} 文件（上限 64MB），将安全校验并原子替换旧数据。',
    zipUploading: '正在解压与校验...',
    zipIdle: '点击选择 .zip 文件上传',
    spjTitle: 'Special Judge (spj.c / spj.cc / tpj.cc)',
    spjHint:
      '上传 {spjC} / {spjCc}（HUSTOJ 协议）或 {tpjCc}（Codeforces {testlib} 协议，支持 exit code 7 部分分），服务端将自动编译并记录 SHA-256 校验和。',
    spjStatus: '当前状态：',
    spjUploading: '正在编译 SPJ...',
    spjIdle: '点击选择 spj.c / spj.cc / tpj.cc 上传并编译',
    spjReady: '已编译就绪',
    spjNotConfigured: '未配置',
  },
  files: {
    title: '当前文件清单（已配对测试点：{count} 组）',
    name: '文件名',
    size: '大小 (Bytes)',
  },
  hints: {
    uploadSuccess: '上传成功，共解析 {count} 组有效测试点',
    uploadFailed: '上传失败',
    spjCompiled: 'SPJ 编译成功并已启用',
    spjCompileFailed: 'SPJ 编译失败，请查看编译器输出',
    spjUploadFailed: '上传 SPJ 失败',
  },
}
