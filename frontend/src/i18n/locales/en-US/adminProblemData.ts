export default {
  title: 'Problem #{id} Test Data & Special Judge',
  actions: {
    backToList: 'Back to Problem List',
    downloadPackage: 'Download Current Package',
  },
  upload: {
    testdataTitle: 'Upload Test Data (.zip)',
    testdataHint:
      'The archive must contain paired {inFile} / {outFile} files (64MB max). It is validated and atomically replaces the existing data.',
    zipUploading: 'Extracting and validating...',
    zipIdle: 'Click to select a .zip file to upload',
    spjTitle: 'Special Judge (spj.c / spj.cc / tpj.cc)',
    spjHint:
      'Upload {spjC} / {spjCc} (HUSTOJ protocol) or {tpjCc} (Codeforces {testlib} protocol, exit code 7 partial scores supported); the server compiles it automatically and records a SHA-256 checksum.',
    spjStatus: 'Current status:',
    spjUploading: 'Compiling SPJ...',
    spjIdle: 'Click to select spj.c / spj.cc / tpj.cc to upload and compile',
    spjReady: 'Compiled and ready',
    spjNotConfigured: 'Not configured',
  },
  files: {
    title: 'Current files (paired test cases: {count})',
    name: 'File name',
    size: 'Size (bytes)',
  },
  hints: {
    uploadSuccess: 'Upload succeeded: {count} valid test cases parsed',
    uploadFailed: 'Upload failed',
    spjCompiled: 'SPJ compiled successfully and enabled',
    spjCompileFailed: 'SPJ compilation failed, please check the compiler output',
    spjUploadFailed: 'SPJ upload failed',
  },
}
