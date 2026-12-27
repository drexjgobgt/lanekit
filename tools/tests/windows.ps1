# Three plain windows for the live tests. They close by themselves after -Secs.
param([int]$Secs = 100)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$cols = 'SteelBlue', 'SeaGreen', 'IndianRed'
$fs = 0..2 | % {
  $f = New-Object Windows.Forms.Form
  $f.Text = "LKTEST-$([char](65+$_))"; $f.StartPosition = 'Manual'
  $f.SetBounds(260 + 120 * $_, 160 + 60 * $_, 700, 440); $f.BackColor = $cols[$_]
  if ($_ -eq 0) { $t = New-Object Windows.Forms.TextBox; $t.Dock = 'Top'; $f.Controls.Add($t) }
  $f.Show(); $f.Hide(); $f.Show(); $f
}
$tm = New-Object Windows.Forms.Timer; $tm.Interval = $Secs * 1000; $tm.Add_Tick({ [Windows.Forms.Application]::Exit() }); $tm.Start()
[Windows.Forms.Application]::Run()

