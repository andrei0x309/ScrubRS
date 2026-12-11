pub struct PadData<'a> {
    pub version: &'a str,
    pub year: &'a str,
    pub month: &'a str,
    pub day: &'a str,
    pub size_bytes: u64,
    pub size_kb: u64,
    pub size_mb: &'a str,
}

pub fn render_pad_xml(d: &PadData<'_>) -> String {
    let v = d.version;
    let repo = "https://github.com/andrei0x309/ScrubRS";
    let raw = "https://raw.githubusercontent.com/andrei0x309/ScrubRS/refs/heads/main";
    let dl = format!("{repo}/releases/download/v{v}/ScrubRS-Setup.exe");
    let pad_url = format!("{raw}/pad.xml");
    let icon_url = format!("{raw}/assets/icon-256.webp");
    let scr_url = format!("{raw}/assets/screenshots/gui_main.webp");

    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<XML_DIZ_INFO>
  <MASTER_PAD_VERSION_INFO>
    <MASTER_PAD_VERSION>4.0</MASTER_PAD_VERSION>
    <MASTER_PAD_EDITOR>ScrubRS xtask</MASTER_PAD_EDITOR>
    <MASTER_PAD_INFO>Portable Application Description (PAD) for ScrubRS</MASTER_PAD_INFO>
  </MASTER_PAD_VERSION_INFO>
  <Company_Info>
    <Company_Name>andrei0x309</Company_Name>
    <Company_WebSite_URL>{repo}</Company_WebSite_URL>
    <Contact_Info>
      <Author_First_Name>Andrei</Author_First_Name>
      <Author_Last_Name>O.</Author_Last_Name>
      <Author_Email>andrei0x309@flashsoft.eu</Author_Email>
      <Contact_First_Name>Andrei</Contact_First_Name>
      <Contact_Last_Name>O.</Contact_Last_Name>
      <Contact_Email>andrei0x309@flashsoft.eu</Contact_Email>
    </Contact_Info>
  </Company_Info>
  <Program_Info>
    <Program_Name>ScrubRS</Program_Name>
    <Program_Version>{v}</Program_Version>
    <Program_Release_Month>{}</Program_Release_Month>
    <Program_Release_Day>{}</Program_Release_Day>
    <Program_Release_Year>{}</Program_Release_Year>
    <Program_Cost_Dollars>0</Program_Cost_Dollars>
    <Program_Cost_Other_Code>USD</Program_Cost_Other_Code>
    <Program_Cost_Other>Free / Open Source (MIT)</Program_Cost_Other>
    <Program_Type>Freeware</Program_Type>
    <Program_Release_Status>Major Update</Program_Release_Status>
    <Program_Install_Support>Install and Uninstall</Program_Install_Support>
    <Program_OS_Support>Win10,Win11,Windows 10,Windows 11</Program_OS_Support>
    <Program_Language>English</Program_Language>
    <Program_Specific_Category>Utilities</Program_Specific_Category>
    <Program_Category_Class>System Utilities::File &amp; Disk Management</Program_Category_Class>
    <Program_System_Requirements>Windows 10 or Windows 11 (x64)</Program_System_Requirements>
    <File_Info>
      <File_Size_Bytes>{}</File_Size_Bytes>
      <File_Size_K>{}</File_Size_K>
      <File_Size_MB>{}</File_Size_MB>
    </File_Info>
    <Expire_Info>
      <Has_Expire_Info>N</Has_Expire_Info>
    </Expire_Info>
  </Program_Info>
  <Program_Descriptions>
    <English>
      <Keywords>file shredder, secure delete, eraser, file wiper, dod 5220.22-m, privacy, rust, windows</Keywords>
      <Char_Desc_45>Fast Windows file and folder shredder.</Char_Desc_45>
      <Char_Desc_80>Lightweight Windows file and folder shredder with GUI, CLI, and context menu.</Char_Desc_80>
      <Char_Desc_250>ScrubRS is a fast, lightweight Windows file and folder shredder written in Rust. It securely overwrites file contents using 1-pass, 2-pass, or 3-pass DoD 5220.22-M algorithms, obfuscates file names, and permanently removes data.</Char_Desc_250>
      <Char_Desc_450>ScrubRS is a fast, lightweight Windows file and folder shredder built in Rust with egui. It permanently erases sensitive files and directories (bypassing the Windows Recycle Bin) using 1-pass zero, 2-pass random+zero, or 3-pass DoD 5220.22-M overwrite modes, randomizes file/folder names before deletion, strips read-only attributes, and integrates directly into the Windows Explorer right-click menu and CLI.</Char_Desc_450>
      <Char_Desc_2000>ScrubRS is a free, open-source Windows file and folder shredder written in Rust. Designed for speed and simplicity, ScrubRS permanently destroys sensitive files and folders without sending them to the Windows Recycle Bin. Key features include: 1-Pass (Zeros), 2-Pass (Random + Zeros), and 3-Pass (DoD 5220.22-M) overwrite algorithms; automatic 24-character hex filename and folder obfuscation prior to unlinking; automatic removal of Windows read-only attributes; dual desktop GUI and headless CLI modes; optional Windows Explorer right-click context menu integration; and single-instance system tray support.</Char_Desc_2000>
    </English>
  </Program_Descriptions>
  <Web_Info>
    <Application_URLs>
      <Application_Info_URL>{repo}</Application_Info_URL>
      <Application_Order_URL>{repo}</Application_Order_URL>
      <Application_Screenshot_URL>{scr_url}</Application_Screenshot_URL>
      <Application_Icon_URL>{icon_url}</Application_Icon_URL>
      <Application_XML_File_URL>{pad_url}</Application_XML_File_URL>
    </Application_URLs>
    <Download_URLs>
      <Primary_Download_URL>{dl}</Primary_Download_URL>
      <Secondary_Download_URL>{repo}/releases</Secondary_Download_URL>
    </Download_URLs>
  </Web_Info>
  <Permissions>
    <Distribution_Permissions>Open source under the MIT License ({repo}/blob/main/LICENSE).</Distribution_Permissions>
    <EULA>MIT License - Provided as-is without warranty.</EULA>
  </Permissions>
</XML_DIZ_INFO>
"#,
        d.month, d.day, d.year, d.size_bytes, d.size_kb, d.size_mb
    )
}
